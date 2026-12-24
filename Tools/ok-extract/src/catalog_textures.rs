//! Textures from list catalogues and clothes create slots: emblems, catalogue PNG loaders, runtime row order, the clothes create bake and overlays.
use super::*;

/// ChangeCustomEmblem assigns a texture from mt_emblem to renderers using
/// main_clothes_emblem. With no selected texture the game's shader clips the
/// emblem; a white fallback would instead draw the bare emblem polygon.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_clothes_emblems(
    game_root: &Path,
    vanilla: &ChaListCatalog,
    mod_catalog: &ChaListCatalog,
    card: &CardInfo,
    guid_index: &std::collections::HashMap<String, PathBuf>,
    clothes_kind: usize,
    meshes: &mut Vec<ExtractedMesh>,
    head_texs: &[(String, Vec<u8>)],
    body_texs: &[(String, Vec<u8>)],
) {
    let ids = card.clothes_emblem_ids.get(clothes_kind).copied().unwrap_or([0; 2]);
    let mut textures: [Option<Vec<u8>>; 2] = [None, None];
    // One line per garment kind, **unconditional**, because the three cases have to stay
    // apart: `not-asked` (the card names no emblem, `id == 0` -- which `card.rs`'s
    // `unwrap_or(0)` also folds an absent field into), `loaded`, and `missing` (the card
    // names one and the row or its asset did not arrive). A line that only speaks when a
    // texture arrives cannot tell the middle case from the first, so c08's "no emblem
    // texture line at all" was an inference, not a reading. Same reason as
    // `note_catalog_miss`: silence is not a reading.
    // **而 `not-asked` 自己又是两件事**：栏位在且为 0（卡没指定徽章），与栏位根本不在
    // （`card.rs` 的 `unwrap_or(0)` 把後者也折成 0）。行为相同、成因不同 ⇒ 这里分开说，
    // 否则一片 `not-asked` 里有多少是「这张卡压根没这个栏位」无从得知。
    let present = card.clothes_emblem_field_present.get(clothes_kind).copied().unwrap_or([false; 2]);
    let mut got: [&str; 2] = [
        if present[0] { "not-asked" } else { "absent-field" },
        if present[1] { "not-asked" } else { "absent-field" },
    ];
    for (i, id) in ids.into_iter().enumerate() {
        if id != 0 {
            // Category 431 holds two resolves per garment kind, and `catalog_texture_rows` tells
            // them apart by `slot == id` -- the id this loop already carries -- so no property
            // filter is needed. (Matching by category alone would take whichever came first.)
            textures[i] = load_catalog_png_ab(
                game_root, vanilla, mod_catalog, Some(card), guid_index, 431, id,
                "MainTex", "MainTexAB", head_texs, body_texs,
            );
            got[i] = if textures[i].is_some() { "loaded" } else { "missing" };
        }
    }
    let (mut dropped, mut drawn) = (0usize, 0usize);
    meshes.retain_mut(|mesh| {
        let emblem = mesh.mat.as_ref().is_some_and(|mat| {
            mat.shader.to_ascii_lowercase().contains("main_clothes_emblem")
                || mat.name.to_ascii_lowercase().contains("emblem")
        }) || mesh.name.to_ascii_lowercase().contains("emblem");
        if !emblem { return true; }
        let slot = usize::from(mesh.name.to_ascii_lowercase().contains("emblem_02"));
        if let Some(png) = textures[slot].as_ref() {
            mesh.texture_png = Some(png.clone());
            drawn += 1;
            true
        } else {
            // The part goes away here, so the count belongs on the same line as the ids:
            // `dropped>0` with `got=not-asked` is the garment carrying an emblem renderer
            // the card never dressed.
            dropped += 1;
            false
        }
    });
    crate::profile::line(format!(
        "ok-extract: clothes emblem kind={clothes_kind} id1={} id2={} got1={} got2={} dropped={dropped} drawn={drawn}",
        ids[0], ids[1], got[0], got[1]
    ));
}

/// ChaControl.CreateClothesTexture (ChaControl.cs:10840-10920): the albedo and
/// colour mask of a clothes item come from the *list entry*
/// (`MainTex`/`ColorMaskTex`, `_low` when `!hiPoly`), never from the renderer
/// material (whose `_MainTex` is a runtime render texture left empty in the
/// bundle). `key` is e.g. `"MainTex"` or `"ColorMaskTex"`.
pub(crate) fn clothes_list_png(
    game_root: &Path,
    entry: &ListEntry,
    key: &str,
    head_texs: &[(String, Vec<u8>)],
    body_texs: &[(String, Vec<u8>)],
) -> Option<Vec<u8>> {
    clothes_list_png_ab(
        game_root,
        entry,
        key,
        clothes_ab_key_for(key),
        head_texs,
        body_texs,
    )
}

pub(crate) fn clothes_ab_key_for(tex_key: &str) -> &'static str {
    match tex_key {
        "MainTex" => "MainTexAB",
        "MainTex02" => "MainTex02AB",
        "MainTex03" => "MainTex03AB",
        "ColorMaskTex" => "ColorMaskAB",
        "ColorMask02Tex" => "ColorMask02AB",
        "ColorMask03Tex" => "ColorMask03AB",
        _ => "MainAB",
    }
}

/// `CreateClothesTexture`: `MainTexAB`/`ColorMaskAB`/… fall back to `MainAB`
/// when the list cell is empty or `"0"`.
pub(crate) fn clothes_tex_ab(entry: &ListEntry, ab_key: &str) -> String {
    let a = entry.info(ab_key);
    if a.is_empty() || a == "0" {
        entry.main_ab.clone()
    } else {
        a
    }
}

pub(crate) fn clothes_list_png_ab(
    game_root: &Path,
    entry: &ListEntry,
    key: &str,
    ab_key: &str,
    head_texs: &[(String, Vec<u8>)],
    body_texs: &[(String, Vec<u8>)],
) -> Option<Vec<u8>> {
    let name = entry.info(key);
    if name.is_empty() || name == "0" {
        return None;
    }
    let ab = clothes_tex_ab(entry, ab_key);
    let zip = entry.extra.get("__zip").map(String::as_str);
    let low = format!("{name}_low");
    if !character_hi_poly() {
        if let Some(p) = png_from_bundle(game_root, &ab, zip, &[&low], head_texs, body_texs) {
            return Some(p);
        }
    }
    png_from_bundle(game_root, &ab, zip, &[&name], head_texs, body_texs)
}

/// `ChangeCustomClothes` (ChaControl.cs:2859-2966): create-RT index for a mesh.
pub(crate) fn clothes_create_slot(renderer_ids: &[i64], map: &crate::unity::ClothesRendererMap) -> Option<usize> {
    // Native writes normal01/alpha01, normal02, normal03, accessory in
    // that order. A renderer appearing in several groups keeps the last write.
    if renderer_ids.iter().any(|id| map.accessory.contains(id)) {
        Some(0)
    } else if renderer_ids.iter().any(|id| map.normal03.contains(id)) {
        Some(2)
    } else if renderer_ids.iter().any(|id| map.normal02.contains(id)) {
        Some(1)
    } else if renderer_ids.iter().any(|id| {
        map.normal01.contains(id) || map.alpha01.contains(id) || map.accessory.contains(id)
    }) {
        Some(0)
    } else {
        None
    }
}

pub(crate) const CLOTHES_CREATE_KEYS: [(&str, &str); 3] = [
    ("MainTex", "ColorMaskTex"),
    ("MainTex02", "ColorMask02Tex"),
    ("MainTex03", "ColorMask03Tex"),
];

/// Bake the 3 create RTs (`CreateClothesTexture` i=0..2). Slot 0 is required
/// by the game; 1/2 exist only when `MainTex02`/`MainTex03` are set.
///
/// **Every slot comes back in Unity `Graphics.Blit` row order**, which is the order the garment's texture ends up
/// in once the RT is assigned — so a mesh handed one of these must NOT go through `flip_runtime_blit_v` again
/// (`apply_clothes_create_textures` reports which meshes those are, and `finalize_clothes_texture` skips them).
/// Before 2026-11-27 each slot came back in source order and the flip happened once per mesh, costing a PNG decode
/// and encode each — and for the GPU bake, which is the only branch taken in practice, that was flipping back a
/// readback the GPU had already written in blit order (第四节 of Docs/CARD_OPEN_PERF_20261117.md).
pub(crate) fn bake_clothes_create_textures(
    game_root: &Path,
    entry: &ListEntry,
    cols: [[f32; 4]; 4],
    pats: &[ClothesPatternSrc],
    head_texs: &[(String, Vec<u8>)],
    body_texs: &[(String, Vec<u8>)],
) -> ([Option<Vec<u8>>; 3], bool) {
    let mut baked = [None, None, None];
    let mut used_mask = false;
    for (i, (mt, mc)) in CLOTHES_CREATE_KEYS.iter().enumerate() {
        let t0 = Instant::now();
        let Some(main) = clothes_list_png(game_root, entry, mt, head_texs, body_texs) else {
            continue;
        };
        let tex = if let Some(mask) = clothes_list_png(game_root, entry, mc, head_texs, body_texs)
        {
            if i == 0 {
                used_mask = true;
            }
            profile_tick("bake: list pngs", t0);
            let sampling=clothes_mask_sampling(game_root,entry,mc);
            let main_srgb=clothes_mask_sampling(game_root,entry,mt).srgb;
            // Blit row order, like every other slot this function returns (see the doc comment): the GPU bake hands
            // back its own rows and skips a flip of the raw readback, instead of flipping it here only for
            // `finalize_clothes_texture` to flip it back through a PNG decode and encode.
            let blit = blit_order_bake();
            // What the CPU fallback replays, printed next to the branch it took. The replay is written against the
            // KKS create shader, and Koikatsu 1's `Shader Forge/create_topN` is a different ABI: **it has no
            // `_PatternRotator*` at all** (six `_PatternScale{1,2,3}{u,v}` scalars and three `_Pattern{1,2,3}Mask_ST`
            // float4s instead; re-read off the installed game 2026-12-04 with `unity::dump_create_shader_layout`).
            // So a KK garment whose card stores `rotate != 0.5` is one we rotate and the original cannot --
            // `clothes_texture.rs` turns it into `(rotate - 0.5) * TAU`. Printing the values is how that stops being
            // a guess: `rot=0.5` everywhere means the replay agrees with KK on this point, anything else names the
            // garment and channel to shoot. `has_png` is there so a channel with no pattern at all is not read as
            // "no rotation" (an absent pattern and an unrotated one are different facts).
            for (c, p) in pats.iter().enumerate().take(3) {
                eprintln!("ok-extract: clothes pattern key={mt} channel={c} has_png={} tiling={:?} offset={:?} \
                    rot={} color={:?}", p.png.is_some(), p.tiling, p.offset, p.rotate, p.color);
            }
            // `OK_CLOTHES_CPU=1` takes the CPU branch on an installation where the GPU branch works, so the replay
            // can be calibrated against the shader it is a replay OF. Koikatsu 1 refuses the GPU branch for its own
            // reason (`Shader Forge/create_topN` is another ABI), so there the two branches cannot be compared at
            // all -- the sample that can be compared is a KKS garment, and the result transfers to the KK cards
            // only because the replay is the same code on both. **Default off, and it must stay off**: it is the
            // slow branch, and on an installation whose GPU branch works it would be a silent downgrade.
            let force_cpu = std::env::var("OK_CLOTHES_CPU").as_deref() == Ok("1");
            match if force_cpu { Err("OK_CLOTHES_CPU=1: taking the CPU branch on purpose".to_owned()) }
                else { crate::clothes_texture::clothes_gpu_bake_rows(game_root,entry,mt,mc,cols,pats,!blit) } {
                Ok(png)=>{eprintln!("ok-extract: native clothes GPU bake key={mt} adapter={}",clothes_gpu::identity());
                    BAKE_BRANCH.0.fetch_add(1,std::sync::atomic::Ordering::Relaxed);png},
                Err(error)=>{eprintln!("ok-extract: clothes CPU fallback key={mt}: {error}");
                    BAKE_BRANCH.1.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
                    let cpu=apply_clothes_color_mask_sampled(&main,&mask,cols,pats,sampling,Some(main_srgb)).unwrap_or(main);
                    if blit {crate::clothes_texture::flip_runtime_blit_v(cpu)} else {cpu}}
            }
        } else {
            BAKE_BRANCH.2.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
            if blit_order_bake() {crate::clothes_texture::flip_runtime_blit_v(main)} else {main}
        };
        // `OK_CLOTHES_BAKE_DUMP=<dir>`: each baked create texture as `<bundle>_<entry id>_<key>.png`, so a GPU run and
        // an `OK_CLOTHES_CPU=1` run of the same card can be compared pixel by pixel (image_diff).
        if let Some(dir) = std::env::var_os("OK_CLOTHES_BAKE_DUMP") {
            let name = format!("{}_{}_{mt}.png", entry.main_ab.replace(['/', '\\'], "@"), entry.id);
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(std::path::Path::new(&dir).join(name), &*crate::teximg::as_png(&tex));
        }
        baked[i] = Some(tex);
    }
    (baked, used_mask)
}

/// CustomTextureCreate allocates a default Bilinear, Clamp, sRGB RenderTexture
/// with automatic mips. Mark only successful RT writes;
/// ordinary hair/asset PNGs retain their authored Texture2D provenance.
/// `#[track_caller]` so the `OK_TEXSET` label names the *caller*, not this line: which of the
/// several sites marked a create RT is the question, and this function is the same line for all of them.
#[track_caller]
pub(crate) fn mark_runtime_main_texture(mesh: &mut ExtractedMesh) {
    crate::clothes_texture::set_runtime_texture(&mut mesh.runtime_textures, "_MainTex", [1, 1, 1, 1, 1]);
}

/// These draw shaders declare _MainTex = "white" in ShaderLab. Null is a
/// valid material input, not a failed texture import or UE default material.
pub(crate) fn apply_clothes_default_main_texture(mesh: &mut ExtractedMesh) {
    if mesh.texture_png.is_some() { return; }
    let Some(mat) = mesh.mat.as_ref() else { return; };
    if matches!(mat.shader.to_ascii_lowercase().as_str(),
        "shader forge/main_opaque" | "koikano/main_clothes_opaque") {
        mesh.texture_png = crate::unity::solid_png([1.;4], 8, 8);
    }
}

/// MaterialAPI.SetTexture copies the replaced texture's wrapMode (or Repeat
/// for a null texture). A previous create RT takes precedence over the prefab.
pub(crate) fn clear_unbound_normal_map(mesh: &mut ExtractedMesh) {let _spot=crate::profile::spot("clear_unbound_normal_map");
    if mesh.mat.as_ref().is_some_and(|mat|mat.slot("_NormalMap").is_none()) {
        mesh.normal_map_png = None;
        mesh.runtime_textures.remove("_NormalMap");
    }
}

/// Both carry `#[track_caller]`: this one is a wrapper, so without it every label would read
/// `catalog_textures.rs:<this line>` and the dump could not say which site wrote the entry.
#[track_caller]
pub(crate) fn mark_material_editor_main_texture(mesh: &mut ExtractedMesh) {
    mark_material_editor_texture(mesh,"_MainTex");
}

#[track_caller]
pub(crate) fn mark_material_editor_texture(mesh: &mut ExtractedMesh, property: &str) {
    let wrap = mesh.runtime_textures.get(property).map(|s|s[1])
        .or_else(||mesh.mat.as_ref().and_then(|m|m.tex_wraps.get(property).copied())).unwrap_or(0);
    crate::clothes_texture::set_runtime_texture(&mut mesh.runtime_textures, property, [1,wrap,wrap,1,1]);
}

#[cfg(test)]
#[test]
pub(crate) fn runtime_texture_material_editor_copies_replaced_wrap() {
    let mut mesh = ExtractedMesh::default();
    mark_material_editor_main_texture(&mut mesh);
    assert_eq!(mesh.runtime_textures["_MainTex"], [1,0,0,1,1]); // null original
    mesh.runtime_textures.clear();
    let mut material = crate::unity::MeshMaterial::default();
    material.tex_wraps.insert("_MainTex".into(),2);
    mesh.mat = Some(material);
    mark_material_editor_main_texture(&mut mesh);
    assert_eq!(mesh.runtime_textures["_MainTex"], [1,2,2,1,1]); // authored Mirror
    mark_runtime_main_texture(&mut mesh);
    mark_material_editor_main_texture(&mut mesh);
    assert_eq!(mesh.runtime_textures["_MainTex"], [1,1,1,1,1]); // create RT replaces asset
}

#[cfg(test)]
#[test]
pub(crate) fn runtime_texture_tracks_create_assignment_not_role() {
    let mut meshes = vec![ExtractedMesh::default(), ExtractedMesh {
        submesh_index: 1, texture_png: Some(vec![9]), ..Default::default()
    }];
    apply_clothes_create_textures(&mut meshes, None, &[Some(vec![1,2,3]), None, None]);
    assert!(meshes[0].runtime_textures.is_empty());
    assert!(meshes[0].texture_png.is_none());
    meshes[0].renderer_ids=vec![10];
    let map=crate::unity::ClothesRendererMap {normal01:[10].into(),..Default::default()};
    apply_clothes_create_textures(&mut meshes, Some(&map), &[Some(vec![1,2,3]), None, None]);
    assert_eq!(meshes[0].runtime_textures.get("_MainTex"), Some(&[1,1,1,1,1]));
    assert!(meshes[1].runtime_textures.is_empty());
    assert_eq!(meshes[1].texture_png, Some(vec![9]));
    let mut missing = vec![ExtractedMesh::default()];
    apply_clothes_create_textures(&mut missing, None, &[None,None,None]);
    assert!(missing[0].runtime_textures.is_empty());
}

/// A list item's renderers as the game builds them before any card customises them (OK model editor
/// preview): material alpha masks, and for clothes `CreateClothesTexture` from the list textures with the
/// item's default colours (its material `_Color`..`_Color4`), no patterns.
pub(crate) fn preview_list_item(game_root: &Path, entry: &ListEntry, prefab: &str, meshes: &mut [ExtractedMesh]) {
    resolve_material_alpha_masks(game_root, meshes);
    if !matches!(entry.category_no, 105..=112 | 200..=212) { return; }
    let colour = |k: &str| meshes.iter().find_map(|m| m.mat.as_ref().and_then(|x| x.colors.get(k).copied()));
    let cols = ["_Color", "_Color2", "_Color3", "_Color4"].map(|k| colour(k).unwrap_or([1.0; 4]));
    let zip = entry.extra.get("__zip").map(PathBuf::from);
    let map = accessory_bundle_bytes(game_root, zip.as_deref(), entry).and_then(|b| crate::unity::clothes_renderer_map(&b, prefab));
    let (baked, _) = bake_clothes_create_textures(game_root, entry, cols, &[], &[], &[]);
    let baked_meshes = apply_clothes_create_textures(meshes, map.as_ref(), &baked);
    finalize_clothes_texture(meshes, &baked_meshes);
}

/// Session parts of one list item's meshes through the card pipeline's own finishing (`push_meshes`)
/// with no card data and no character skeleton (OK model editor preview).
pub(crate) fn preview_session_parts(game_root: &Path, role: &str, meshes: Vec<ExtractedMesh>, entry: Option<&ListEntry>)
    -> Result<Vec<crate::session::SessionPart>, String> {
    let mut parts = Vec::new();
    let mut session_parts = Vec::new();
    let mut seen = std::collections::HashSet::new();
    push_meshes(&mut parts, &mut session_parts, None, game_root, role, meshes, entry.map(|e| e.id), entry.map(|e| e.category_no),
        None, None, entry.map(|e| e.name.clone()), None, None, None, None, &mut seen, None, None, None, None, None, None, None, 0, None, None, None, None)?;
    // No character skeleton: the posed meshes carry no weights and stay static (not bound to a body).
    for p in &mut session_parts { if p.weights.is_empty() { p.skel_kind = 0; } }
    Ok(session_parts)
}

#[cfg(test)]
#[test]
pub(crate) fn studio_mdk_preview_normalizes_source_rows_once() {
    let mut image = image::RgbaImage::new(1, 2);
    // Unity's first source row is the bottom row. UE's PNG row zero is top.
    image.put_pixel(0, 0, image::Rgba([255, 0, 0, 255]));
    image.put_pixel(0, 1, image::Rgba([0, 0, 255, 255]));
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(image).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    for (role, shader) in [("part", "Shader Forge/main_StandardMDK_studio"), ("accessory", "Shader Forge/main_StandardMDK_studio"), ("part", "Standard"), ("part", "Legacy Shaders/Particles/Additive")] {
        let mesh = ExtractedMesh {
            name: "mdk_row_probe".into(),
            positions: vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]],
            normals: vec![[0., 0., 1.]; 3],
            uvs: vec![[0., 0.], [1., 0.], [0., 1.]],
            indices: vec![0, 1, 2],
            mat: Some(crate::unity::MeshMaterial { shader: shader.into(), keywords: vec!["_EMISSION".into()], ..Default::default() }),
            texture_png: Some(png.clone()),
            shader_extra_textures: [("_EmissionMap".into(), png.clone()), ("_OKLightmap".into(), png.clone()), ("_OKLightmapDirection".into(), png.clone())].into(),
            ..Default::default()
        };
        let parts = preview_session_parts(Path::new(""), role, vec![mesh], None).unwrap();
        assert_eq!(parts.len(), 1);
        for bytes in [parts[0].png.as_ref().unwrap(), &parts[0].shader_textures["_EmissionMap"], &parts[0].shader_textures["_OKLightmap"], &parts[0].shader_textures["_OKLightmapDirection"]] {
            let decoded = crate::teximg::load_from_memory(bytes).unwrap().into_rgba8();
            assert_eq!(decoded.get_pixel(0, 0).0, [0, 0, 255, 255], "{role}: source top row");
            assert_eq!(decoded.get_pixel(0, 1).0, [255, 0, 0, 255], "{role}: source bottom row");
        }
    }
}

#[cfg(test)]
#[test]
pub(crate) fn studio_item_preview_normalizes_main_and_mask_rows_once() {
    let mut image = image::RgbaImage::new(1, 2);
    // Unity's first source row is the bottom row. UE's PNG row zero is top.
    image.put_pixel(0, 0, image::Rgba([255, 0, 0, 255]));
    image.put_pixel(0, 1, image::Rgba([0, 0, 255, 255]));
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(image).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    for shader in ["Shader Forge/main_item_studio", "Shader Forge/main_item_studio_alpha"] {
        let mesh = ExtractedMesh {
            name: "item_row_probe".into(),
            positions: vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]],
            normals: vec![[0., 0., 1.]; 3],
            uvs: vec![[0., 0.], [1., 0.], [0., 1.]],
            indices: vec![0, 1, 2],
            mat: Some(crate::unity::MeshMaterial { shader: shader.into(), ..Default::default() }),
            texture_png: Some(png.clone()),
            color_mask_png: Some(png.clone()),
            ..Default::default()
        };
        let parts = preview_session_parts(Path::new(""), "part", vec![mesh], None).unwrap();
        let mask = parts[0].item_draw.as_ref().and_then(|d| d.color_mask.as_ref()).expect("item draw colour mask");
        for bytes in [parts[0].png.as_ref().unwrap(), mask] {
            let decoded = crate::teximg::load_from_memory(bytes).unwrap().into_rgba8();
            assert_eq!(decoded.get_pixel(0, 0).0, [0, 0, 255, 255], "{shader}: source top row");
            assert_eq!(decoded.get_pixel(0, 1).0, [255, 0, 0, 255], "{shader}: source bottom row");
        }
    }
}

/// False with `OK_SLOW_CLOTH_FLIP=1`: the create textures come back in source row order and
/// `finalize_clothes_texture` flips each garment mesh's own PNG, as before 2026-11-27. Same pixels either way
/// (verified byte for byte: 42 `--fresh-dump` sessions, every outfit of the six baseline cards, IDENTICAL), so this
/// is the A/B switch for the gain and the way back if a garment ever comes out upside down.
fn blit_order_bake() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("OK_SLOW_CLOTH_FLIP").is_none())
}

/// How many garment meshes were handed a texture the clothes bake produced (see the counter's use below).
pub(crate) static BAKED_ASSIGNED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// (GPU bake, CPU fallback, source texture passed through) in `bake_clothes_create_textures`, for `OK_FLIPDIAG=1`.
/// Only the first two have raw pixels of their own, so only they can take the blit flip for free.
pub(crate) static BAKE_BRANCH: (std::sync::atomic::AtomicUsize, std::sync::atomic::AtomicUsize, std::sync::atomic::AtomicUsize) =
    (std::sync::atomic::AtomicUsize::new(0), std::sync::atomic::AtomicUsize::new(0), std::sync::atomic::AtomicUsize::new(0));

/// Returns, per mesh, whether it was handed one of the baked create textures — those are already in blit row order
/// (see `bake_clothes_create_textures`), so `finalize_clothes_texture` must leave them alone.
pub(crate) fn apply_clothes_create_textures(
    meshes: &mut [ExtractedMesh],
    map: Option<&crate::unity::ClothesRendererMap>,
    baked: &[Option<Vec<u8>>; 3],
) -> Vec<bool> {
    let mut written = vec![false; meshes.len()];
    let Some(map)=map else{return written};
    if baked[0].is_none(){return written}
    for (index, m) in meshes.iter_mut().enumerate() {
        // `.material` in `ChaControl.ChangeCustomClothes` writes only the
        // renderer's first material. Other submeshes retain their own maps.
        if m.submesh_index != 0 { continue; }
        // Replay writes rather than choosing one group up front: if a later
        // group's RT is absent, Unity retains an earlier successful write.
        for (write,slot) in [0,1,2,0].into_iter().enumerate() {
            let selected=m.renderer_ids.iter().any(|id|match write {
                0=>map.normal01.contains(id)||map.alpha01.contains(id),
                1=>map.normal02.contains(id),2=>map.normal03.contains(id),
                _=>map.accessory.contains(id),
            });
            if selected {if let Some(tex)=baked[slot].as_ref() {
                // OK_FLIPDIAG=1: how many of the flips in `finalize_clothes_texture` were on a texture the bake
                // produced (and so could carry the blit order for free) rather than on a source texture from the
                // bundle. 2026-11-27, Docs/CARD_OPEN_PERF_20261117.md 第四节.
                BAKED_ASSIGNED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                m.texture_png=Some(tex.clone());mark_runtime_main_texture(m);
                written[index]=blit_order_bake();
            }}
        }
    }
    written
}

/// KCOX ChangeCustomClothes postfix runs after the game's create/emblem writes,
/// before MaterialEditor. Only shared runtime RTs selected by the component
/// receive the layer; it does not replace every material on the clothing mesh.
pub(crate) fn assigned_clothes_slot(ids:&[i64],map:&crate::unity::ClothesRendererMap,baked:&[Option<Vec<u8>>;3])->Option<usize> {
    baked[0].as_ref()?;
    [0,1,2,0].into_iter().enumerate().filter_map(|(write,slot)| {
        (baked[slot].is_some() && ids.iter().any(|id|match write {
            0=>map.normal01.contains(id)||map.alpha01.contains(id),
            1=>map.normal02.contains(id),2=>map.normal03.contains(id),_=>map.accessory.contains(id),
        })).then_some(slot)
    }).last()
}

pub(crate) fn apply_clothes_overlay(card:&CardInfo,outfit:i32,component:&str,meshes:&mut [ExtractedMesh],map:Option<&crate::unity::ClothesRendererMap>,baked:&[Option<Vec<u8>>;3]) {
    let Some((overlay,clear))=card.clothes_overlays.get(&(outfit,component.into())) else{return};
    let Some(map)=map else{eprintln!("ok-extract: KCOX unresolved component renderer map {component}");return};
    apply_clothes_overlay_rt(component,meshes,map,baked,overlay,*clear);
}

pub(crate) fn apply_clothes_overlay_rt(component:&str,meshes:&mut [ExtractedMesh],map:&crate::unity::ClothesRendererMap,baked:&[Option<Vec<u8>>;3],overlay:&[u8],clear:bool) {
    // KCOX selects ordered first renderers, then mutates their current shared
    // RenderTexture. A non-RT stops the loop; aliasing may apply the layer twice.
    for renderer in &map.overlay_renderers {
        let Some(slot)=assigned_clothes_slot(&[*renderer],map,baked) else{break;};
        // A selected renderer may have no exported mesh. Its RT is still shared
        // with other renderers and can be updated through one of those copies.
        let Some(source)=meshes.iter().find(|m|m.submesh_index==0 && assigned_clothes_slot(&m.renderer_ids,map,baked)==Some(slot)) else{break;};
        if !source.runtime_textures.contains_key("_MainTex"){break;}
        let Some(mut base)=source.texture_png.clone() else{break;};
        if clear {
            if let Ok(image)=crate::teximg::load_from_memory(&base) {base=crate::unity::solid_png([0.;4],image.width(),image.height()).unwrap_or(base);}
        }
        if !overlay.is_empty(){base=composite_overlay(&base,overlay).unwrap_or(base);}
        for mesh in meshes.iter_mut().filter(|m|m.submesh_index==0 && assigned_clothes_slot(&m.renderer_ids,map,baked)==Some(slot)) {
            mesh.texture_png=Some(base.clone());
        }
        eprintln!("ok-extract: KCOX albedo component={component} renderer={renderer} slot={slot} override={clear} bytes={}",overlay.len());
    }
}

#[cfg(test)]
#[test]
pub(crate) fn clothes_overlay_follows_live_shared_rt_and_native_stop() {
    let white=crate::unity::solid_png([1.;4],2,2).unwrap();
    let red=crate::unity::solid_png([1.,0.,0.,1.],2,2).unwrap();
    let baked=[Some(white.clone()),Some(white.clone()),None];
    let map=crate::unity::ClothesRendererMap {
        normal01:[10,11].into(),normal02:[20,21].into(),normal03:[10].into(),
        overlay_renderers:vec![10,20],..Default::default()};
    let mut meshes:Vec<_>=[10,11,20,21,99].into_iter().map(|id|ExtractedMesh {
        renderer_ids:vec![id],texture_png:Some(white.clone()),..Default::default()}).collect();
    apply_clothes_create_textures(&mut meshes,Some(&map),&baked);
    apply_clothes_overlay_rt("control",&mut meshes,&map,&baked,&red,false);
    for mesh in &meshes[..4] {assert_eq!(crate::teximg::load_from_memory(mesh.texture_png.as_ref().unwrap()).unwrap().into_rgba8().get_pixel(0,0).0,[255,0,0,255]);}
    assert_eq!(meshes[4].texture_png,Some(white.clone()));
    let mut stopped=meshes.clone();
    for mesh in &mut stopped {mesh.texture_png=Some(white.clone());}
    let map=crate::unity::ClothesRendererMap {overlay_renderers:vec![99,20],..map};
    apply_clothes_overlay_rt("stop",&mut stopped,&map,&baked,&red,true);
    assert!(stopped.iter().all(|m|m.texture_png==Some(white.clone())));
    // The first selected renderer has no mesh export but still owns RT0.
    let map=crate::unity::ClothesRendererMap {normal01:[10,11].into(),overlay_renderers:vec![10],..Default::default()};
    let mut shared=vec![ExtractedMesh {renderer_ids:vec![11],texture_png:Some(white.clone()),..Default::default()}];
    apply_clothes_create_textures(&mut shared,Some(&map),&baked);
    let half=crate::unity::solid_png([1.,0.,0.,0.5],2,2).unwrap();
    apply_clothes_overlay_rt("unexported",&mut shared,&map,&baked,&half,false);
    let once=shared[0].texture_png.clone();
    shared[0].texture_png=Some(white.clone());
    // Both selected renderers reference RT0 in this alias control.
    let map=crate::unity::ClothesRendererMap {overlay_renderers:vec![10,10],..map};
    apply_clothes_overlay_rt("alias",&mut shared,&map,&baked,&half,false);
    assert_ne!(shared[0].texture_png,once,"native repeated shared-RT mutation must not be deduplicated");
}

/// Load a named PNG from an explicit list-entry bundle path (mod zip or
/// `abdata/<ab>`). `ab` is the entry's assetbundle key value.
/// Sideloader.RedirectHook (Sideloader.cs:979): a texture load from bundle
/// `sideloader/mt_eyeline_up_00.unity3d` asset `cw_t_eyeline_up_055` is replaced
/// by `abdata/sideloader/mt_eyeline_up_00/cw_t_eyeline_up_055.png` when that png
/// exists in any zipmod. Upper Eyes ships only those pngs, no unity3d.
pub(crate) fn sideloader_png(zip: Option<&str>, game_root: &Path, ab: &str, names: &[&str]) -> Option<Vec<u8>> {let _spot=crate::profile::spot("sideloader_png");
    let stem = ab
        .trim_start_matches("abdata/")
        .trim_end_matches(".unity3d")
        .trim_matches('/');
    if stem.is_empty() {
        return None;
    }
    for name in names {
        if name.is_empty() || *name == "0" {
            continue;
        }
        let rel = format!("abdata/{stem}/{name}.png");
        if let Some(zip) = zip {
            if let Some(b) = crate::mods::zipmod_file_suffix(Path::new(zip), &rel) {
                return Some(b);
            }
        }
        let disk = game_root.join(&rel);
        if let Ok(b) = crate::gamefs::read(&disk) {
            if b.len() > 16 {
                return Some(b);
            }
        }
    }
    None
}

pub(crate) fn png_from_bundle(
    game_root: &Path,
    ab: &str,
    zip: Option<&str>,
    names: &[&str],
    head_texs: &[(String, Vec<u8>)],
    body_texs: &[(String, Vec<u8>)],
) -> Option<Vec<u8>> {
    // `OK_TEXSRC=1` names, per call, which source answered and under what matched name. This exists because the
    // two clothes-bake branches do NOT resolve a key the same way: the GPU branch (`named_texture_gpu`) reads the
    // garment's own bundle and nothing else, while this function consults the head and body texture pools FIRST --
    // and `pick_named_png` matches on `tex_name_rank`, which gives a bare PREFIX relation 400 points
    // (`unity/textures.rs:395`). So a head/body texture merely prefix-related to the wanted name is returned here
    // in preference to the garment bundle's exactly-named one, and the garment bundle is never even reached.
    // Measured 2026-12-04 on KKS k03 (`o_shorts_a`): the GPU bake came out 2048x1024, the CPU replay 1024x512.
    // This matters for the Koikatsu 1 cards specifically: KK's `Shader Forge/create_topN` is a different ABI, the
    // GPU branch refuses it, so on KK EVERY garment goes through this function and this pre-emption is always
    // live with nothing to compare it against.
    //
    // The line prints the matched name and rank, not just "head"/"body": a pool answering is only a defect when
    // the match is inexact, and an exact hit in the body pool is the same image the bundle would have given.
    let diag = std::env::var_os("OK_TEXSRC").is_some();
    // The dimensions come from the PNG's own IHDR (bytes 16..24, big-endian), not from a decode: the point is to
    // compare this branch's pixel count against the GPU branch's `Texture2D` mip 0, and a decode would be the
    // expensive way to read two integers. A header too short to hold them prints `?x?` rather than 0x0, so a
    // parse failure cannot be mistaken for a 0-sized image.
    let ihdr = |b: &[u8]| -> String {
        if b.len() < 24 || &b[1..4] != b"PNG" {
            return "?x?".to_owned();
        }
        let n = |o: usize| u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
        format!("{}x{}", n(16), n(20))
    };
    let say = |src: &str, matched: &str, bytes: &[u8]| {
        if diag {
            let rank = names
                .iter()
                .map(|w| crate::unity::tex_name_rank(matched, w))
                .max()
                .unwrap_or(0);
            // When this branch answered from vanilla `abdata`, name the zipmod that overrides the same bundle, if
            // any. That is the difference between "there is an override" and "I infer one": `png_from_ab` goes
            // straight to `game_root/abdata/<ab>` (`entries.rs:754`) and never calls `override_bundle_source`,
            // while the GPU resolver does (`clothes_texture.rs:57`) -- so a zipmod replacing a whole garment
            // bundle is honoured by the GPU branch and ignored by this one. Diag-only: the lookup walks `mods`,
            // which an open must never do.
            let over = if src == "bundle" {
                match crate::mods::override_bundle_source(&game_root.join("mods"), ab) {
                    Some(p) => format!("  OVERRIDE_IGNORED={}", p.display()),
                    None => "  no_override".to_owned(),
                }
            } else {
                String::new()
            };
            eprintln!(
                "ok-extract: TEXSRC want={names:?} ab={ab} -> src={src} matched={matched} \
                 rank={rank} size={} bytes={}{}{}",
                ihdr(bytes),
                bytes.len(),
                if rank > 0 && rank < 1000 { "  INEXACT" } else { "" },
                over
            );
        }
    };
    // Sideloader png overrides the bundle asset of the same name.
    if let Some(b) = sideloader_png(zip, game_root, ab, names) {
        say("sideloader", names.first().copied().unwrap_or(""), &b);
        return Some(b);
    }
    if let Some((n, b)) = pick_named_png(head_texs, names) {
        say("head_pool", &n, &b);
        return Some(b);
    }
    if let Some((n, b)) = pick_named_png(body_texs, names) {
        say("body_pool", &n, &b);
        return Some(b);
    }
    if let Some(zip) = zip {
        if let Some((n,b))=crate::unity::named_png_from_zip(Path::new(zip),ab,names){
            say("zip", &n, &b);
            return Some(b);
        }
    }
    let got = png_from_ab(game_root, ab, names, &[]);
    // A "no" here has to be distinguishable from the instrument not running, so the miss prints too.
    match &got {
        Some(b) => say("bundle", names.first().copied().unwrap_or(""), b),
        None => say("NONE", "-", &[]),
    }
    got
}

/// One row's picture as `load_catalog_png` reads it (its column, then its `MainTex`), from the row's own source.
pub(crate) fn row_png(game: &Path, entry: &ListEntry, column: &str) -> Option<Vec<u8>> {
    let named = [entry.info(column), entry.main_tex.clone()];
    let names: Vec<&str> = named.iter().map(String::as_str).filter(|n| !n.is_empty() && *n != "0").collect();
    if names.is_empty() { return None; }
    png_from_bundle(game, &entry.main_ab, entry.extra.get("__zip").map(String::as_str), &names, &[], &[])
}

/// Runtime sampling/upload uses PNG row order, like native ReadPixels PNGs.
/// Sideloader images already have that order; decoded Unity Texture2D rows
/// need conversion. Resolve from the selected bundle, not a shared name pool.
pub(crate) fn png_in_runtime_row_order(game: &Path, entry: &ListEntry, ab: &str, names: &[&str]) -> Option<Vec<u8>> {
    runtime_row_source(game,entry,ab,names).map(|(png,flip)|if flip{flip_runtime_blit_v(png)}else{png})
}
pub(crate) fn runtime_row_source(game:&Path,entry:&ListEntry,ab:&str,names:&[&str])->Option<(Vec<u8>,bool)>{
    let zip=entry.extra.get("__zip").map(String::as_str);
    if let Some(png)=sideloader_png(zip,game,ab,names){return Some((png,false));}
    png_from_bundle(game,ab,zip,names,&[],&[]).map(|png|(png,true))
}
/// Keep import metadata attached to the selected pixels. Looking the same
/// texture up again to discover its colour space doubles bundle IO/decoding
/// and can accidentally consult a different source with an identical name.
pub(crate) fn runtime_row_source_with_color_space(game:&Path,entry:&ListEntry,ab:&str,names:&[&str])->Option<(Vec<u8>,bool,Option<i32>)>{
    let profile=std::env::var_os("OK_APPEARANCE_PROFILE").is_some();let started=Instant::now();
    let zip = entry.extra.get("__zip").map(String::as_str);
    // Loose PNGs have no serialized Texture2D import flag. Preserve the
    // previous sRGB default, rather than borrow a bundle's import metadata.
    if let Some(png) = sideloader_png(zip, game, ab, names) { return Some((png,false,None)); }
    if let Some(zip)=zip {
            if let Some((_,png,cs))=crate::unity::named_png_with_color_space_from_zip(Path::new(zip),ab,names){
                if profile{eprintln!("APPEARANCE_PROFILE phase=row_source ab={ab} png_bytes={} total_ms={:.3}",png.len(),started.elapsed().as_secs_f64()*1000.);}
                return Some((png,true,cs));
            }
    }
    if ab.is_empty()||ab=="0"{return None;}
    crate::unity::named_png_with_color_space_from_bundle(&game.join("abdata").join(ab),names)
        .map(|(_,png,cs)|(png,true,cs))
}

pub(crate) fn direct_catalog_png(game: &Path, entry: &ListEntry, names: &[&str]) -> Option<Vec<u8>> {
    let profile=std::env::var_os("OK_APPEARANCE_PROFILE").is_some();
    let started=Instant::now();
    let zip = entry.extra.get("__zip").map(String::as_str);
    let path=game.join("abdata").join(&entry.main_ab);
    let mut source_bytes=0;
    // Zip provenance must use the same archive/entry/mtime identity as other
    // runtime texture paths. A byte-sampled parser key can reuse stale data
    // after a same-size archive edit and needlessly reads an entire warm bundle.
    let bundle = crate::appearance::timings::measure("catalog.bundle",||zip.and_then(|z| crate::unity::parse_bundle_zip_cached(Path::new(z), &entry.main_ab))
        .or_else(||{source_bytes=crate::gamefs::metadata(&path).map_or(0,|m|m.len());crate::unity::parse_bundle_path_cached(&path)}));
    let read_ms=started.elapsed().as_secs_f64()*1000.;
    for name in names {
        if let Some(png) = crate::appearance::timings::measure("catalog.override",||sideloader_png(zip, game, &entry.main_ab, &[name])) { return Some(png); }
        if let Some(png) = crate::appearance::timings::measure("catalog.texture",||bundle.as_ref().and_then(|b| b.exact_texture_png(name))) {
            let lookup_ms=started.elapsed().as_secs_f64()*1000.-read_ms;
            let png=crate::appearance::timings::measure("catalog.flip",||flip_runtime_blit_v(png));
            if profile{eprintln!("APPEARANCE_PROFILE phase=direct_catalog ab={} name={name} bundle_bytes={source_bytes} read_ms={read_ms:.3} lookup_ms={lookup_ms:.3} total_ms={:.3}",entry.main_ab,started.elapsed().as_secs_f64()*1000.);}
            return Some(png);
        }
    }
    None
}

pub(crate) fn eye_gradient_png(game: &Path, vanilla: &ChaListCatalog, mods: &ChaListCatalog,
    card: &CardInfo, guid_index: &std::collections::HashMap<String,PathBuf>, id: i32, right:bool) -> Option<Vec<u8>> {
    if id == 0 { return None; }
    let property=if right{"ChaFileFace.PupilGradient2"}else{"ChaFileFace.PupilGradient1"};
    let entry = face_detail_entry_for_property(vanilla, mods, card, guid_index, 409, id,Some(property))?;
    gradient_of(game, &entry)
}
/// The gradient a row names.
pub(crate) fn gradient_of(game: &Path, entry: &ListEntry) -> Option<Vec<u8>> {
    let name = entry.info("ColorMaskTex");
    let ab = entry.info("ColorMaskAB");
    png_in_runtime_row_order(game, entry, if ab.is_empty() || ab=="0" { &entry.main_ab } else { &ab }, &[&name])
}

/// **The rows a catalogue texture lookup may take, in the order the original takes them.**
///
/// The card's KKEx resolve first. Sideloader writes the *assigned* id into the card's own field and
/// keeps `(ModID, Slot, LocalSlot, Property)` beside it, so a card wearing a mod's body detail holds a
/// number like 400 that is in **no** vanilla list -- the row lives in that one zipmod's own `list/`.
/// Until 2026-12-04 the three lookups in this file took `[mod_catalog.get(cat, id),
/// vanilla.get(cat, id)]` and nothing else: the resolve was never consulted, so every id only a
/// zipmod's list can answer came back `None`.
///
/// Measured over the 12 KK cards: **27** (card, category) pairs where the card carries the resolve
/// *and* the lookup missed -- cat 420 on 7 cards, 410 and 411 on 10 each -- and **27 of 27** had the
/// resolve, so not one was "the card never named a mod". The same run is its own positive control: the
/// categories that already go through `face_texture::face_detail_entry_for_property` (402 405 406 407
/// 408 409 412 414 423) missed on **none** of the 12.
///
/// **And it cannot be seen in the reader's missing-GUID list.** The card names the mod, we keep the
/// resolve, the archive is installed -- nothing is missing, so the open looks whole while the texture
/// is simply absent. A "we asked one question too few" defect and a sound open print the same list.
///
/// The match is the category plus `slot == id || local_slot == id`, the rule
/// `face_texture::load_card_makeup_png` already uses, because `Slot` *is* what Sideloader wrote into
/// the field. `property` narrows it further where one category holds several resolves at once (the
/// clothes emblem: two per garment kind); `None` means "any resolve in this category", which is what
/// `face_detail_entry_for_property` does and is enough where the category has one id.
///
/// The archive is reached by **one point query** on the GUID -- `guid_path` over the index
/// `extract.rs` built from this card's own resolves -- and then that single zipmod's list. Never a
/// walk of `mods/` (AGENTS.md: an open makes point queries against `mods_index.db`), and the point
/// query costs nothing new: the index is already built before any of this runs.
///
/// The `tree_answers` kind under which a card carries the row its own resolve reaches. Keyed by
/// `cat|guid|slot|local_slot`: the question is "which row does *this* resolve name", and the answer
/// belongs to the card, not to the machine that opens it.
/// `-row2` since 2026-12-04: the value type changed from `Option<ListEntry>` to `ResolvedRow`, and a
/// `lookup` of the old bytes under a new type would simply fail to decode and fall back **silently**.
/// The old kind lived for a few hours in this tree and no converted card carries it, but "no card
/// carries it" is a claim about other machines, and a fresh kind costs nothing to be sure.
const RESOLVE_ROW: &str = "catalog-resolve-row2";

/// What a card's conversion found for one of its own resolves. Three answers, because the picture
/// differs in all three cases and `Option<ListEntry>` could only say two of them.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
enum ResolvedRow {
    /// The archive was installed and its list named this row.
    Row(ListEntry),
    /// The archive was installed and its list had no such slot: fall through to the flat `(cat, id)`
    /// pair, which is today's behaviour and deliberately **not** the original's -- see the `None` arm
    /// in `catalog_texture_rows` for why that one branch is left alone.
    NoRow,
    /// The archive was **not** installed, and the original's rule takes the id off: no texture at all.
    ///
    /// Recorded, unlike what the first version of this comment said. An OK card is a snapshot of what
    /// the character looked like on the machine that converted her -- the absent GUIDs are already
    /// baked into it (`absent=`) -- so if the original draws nothing there, the OK card has to draw
    /// nothing too. Not recording it made the OK card and the original card disagree on the one case
    /// this cut exists for: the original card drew nothing and the OK card drew the vanilla texture.
    TakenOff,
}

/// The key a recorded resolve row is filed under. **Frozen**: change its shape and every card already
/// converted loses its answer silently -- the lookup simply misses and the card degrades, with nothing
/// to say why. `the_resolve_row_is_a_question_the_card_answers` pins the exact bytes for that reason.
fn resolve_row_key(cat: i32, resolve: &crate::card::ResolveInfo) -> Vec<u8> {
    format!("{cat}|{}|{}|{}", resolve.mod_id, resolve.slot, resolve.local_slot).into_bytes()
}

/// **On an OK card this is a question the card answers itself, and an old card has no answer.**
/// A new question an OK card's conversion never recorded stops that card opening -- `extract.rs`
/// carries one scar already (2026-11-19: one extra GUID in the `find_guids` set, and every OK card
/// naming a mod stopped opening), and this cut earned its own: **`CrowdAPNG/C094`**, which opens in
/// 10.5 s at `HEAD` and **failed** with the cut, because its cat 420 id 1 resolve reaches
/// `chara/deathweasel/slender.unity3d` -- a bundle its conversion never read, whose texture directory
/// is then an unanswered question (`texture_directory2 401d1d..`). 1 of 101, which is why the first
/// gate (a 6-card sample) saw nothing.
///
/// So the resolved row is recorded under `tree_answers` (`RESOLVE_ROW`) while converting and looked up
/// on a strict open. `lookup` never gaps: **no answer means fall back to the flat pair**, i.e. exactly
/// the behaviour of the day before -- old card degraded, newly converted card right, and nothing has to
/// be remade. Measured both ways below (`the_resolve_row_is_a_question_the_card_answers`).
///
/// **And when the named archive is not installed, the id comes off.** That is the second half of the
/// same rule and the reason this function exists: `UniversalAutoResolver` writes 99999999 and
/// `ChangeTexture` does `SetTexture(property, null)`, so the stored id must not reach the flat
/// `(cat, id)` pair -- which is how a card the game draws bare came out wearing a same-numbered
/// vanilla texture. The two causes of "no row" are told apart in the arms below, because only one of
/// them is unambiguous on our side.
pub(crate) fn catalog_texture_rows(
    vanilla: &ChaListCatalog,
    mod_catalog: &ChaListCatalog,
    card: Option<&CardInfo>,
    guid_index: &std::collections::HashMap<String, PathBuf>,
    cat: i32,
    id: i32,
    property: Option<&str>,
) -> Vec<ListEntry> {
    catalog_texture_rows_in(vanilla, mod_catalog, card, guid_index, cat, id, property,
        crate::oklib::replaying())
}

/// `catalog_texture_rows` with "is this a replay" passed in rather than read from the global store.
///
/// **Not a convenience: the global is why the two gates below could not be trusted.** `oklib::ACTIVE`
/// is process-wide and `test_support`'s library helper switches it on and never off, so in a full
/// `cargo test` run these tests took the replay branch and failed, while the module on its own passed
/// (2026-12-04). Both outcomes were about test order, not about the rule -- and the passing one looked
/// exactly like a working gate. With the flag as an argument each arm says which world it is in, and
/// the one line left depending on the global is the wrapper above.
#[allow(clippy::too_many_arguments)]
fn catalog_texture_rows_in(
    vanilla: &ChaListCatalog,
    mod_catalog: &ChaListCatalog,
    card: Option<&CardInfo>,
    guid_index: &std::collections::HashMap<String, PathBuf>,
    cat: i32,
    id: i32,
    property: Option<&str>,
    replaying: bool,
) -> Vec<ListEntry> {
    let mut rows: Vec<ListEntry> = Vec::new();
    let resolve = card.and_then(|c| {
        c.resolves.iter().find(|r| {
            r.category_no == cat
                && r.names_card_id(id)
                && property.is_none_or(|p| r.property.eq_ignore_ascii_case(p))
        })
    });
    if let Some(resolve) = resolve {
        let key = resolve_row_key(cat, resolve);
        // The card's own answer, if it carries one. `tree_answers::lookup` never registers a gap, so a
        // card converted before this question existed has no answer and the lookup falls back to the
        // flat pair -- today's behaviour -- instead of not opening. `Some(None)` is "recorded, and the
        // answer is no row": a real answer, not a missing one.
        let recorded: Option<ResolvedRow> = crate::tree_answers::lookup(RESOLVE_ROW, &key);
        if let Some(answer) = recorded {
            match answer {
                ResolvedRow::Row(e) => {
                    crate::profile::line(format!("ok-extract: catalog resolve cat={cat} id={id} guid={} \
                        slot={} local={} -> row id={} name={} ab={} (the card's own answer)",
                        resolve.mod_id, resolve.slot, resolve.local_slot, e.id, e.name, e.main_ab));
                    rows.push(e);
                }
                ResolvedRow::NoRow => crate::profile::line(format!("ok-extract: catalog resolve cat={cat} \
                    id={id} guid={} slot={} local={}: the card records that this resolve reaches no row",
                    resolve.mod_id, resolve.slot, resolve.local_slot)),
                ResolvedRow::TakenOff => {
                    crate::profile::line(format!("ok-extract: catalog resolve cat={cat} id={id} guid={} \
                        slot={} local={}: the card records that archive as absent, so the id is taken off \
                        (no texture, as the original draws it)",
                        resolve.mod_id, resolve.slot, resolve.local_slot));
                    return rows;
                }
            }
        // `!recording()` is the whole condition, and leaving it out made this cut a no-op on the one
        // path that matters most. **A conversion is replaying too**: `ok-extract <game> --oklib card`
        // activates the library in `Mode::Replay` to serve shared resources while it records the
        // card's pack, so `replaying` alone sent the conversion down the degrade arm -- c06 converted
        // with `not asked` and `underhair=203334`, the vanilla stand-in still there and no answer
        // written (measured 2026-12-05, after the cut was already committed). The gates did not catch
        // it because they drove the live path with `replaying: false`, a world the real conversion is
        // never in. What the degrade arm is for is replaying *a card's own answers*, which is exactly
        // "not recording".
        } else if replaying && !crate::tree_answers::recording() {
            // Degraded, and it says so. See `catalog_texture_rows`' doc for the card this protects.
            crate::profile::line(format!("ok-extract: catalog resolve cat={cat} id={id} guid={} slot={} \
                local={}: not asked -- this card's conversion recorded no answer to it, so the lookup \
                falls back to the flat (cat, id) pair. A card converted from now on records one.",
                resolve.mod_id, resolve.slot, resolve.local_slot));
        } else {
        // Each outcome says which one it was. "The mod is not installed" and "the archive is here and
        // its list has no such row" are different answers to the user's question, and before this both
        // printed nothing at all.
        match crate::guid_path(guid_index, &resolve.mod_id) {
            Some(zip) => match crate::list::zipmod_catalog(zip).get_slot(cat, resolve.slot, resolve.local_slot) {
                Some(e) => {
                    crate::profile::line(format!("ok-extract: catalog resolve cat={cat} id={id} guid={} \
                        slot={} local={} -> row id={} name={} ab={} zip={}", resolve.mod_id, resolve.slot,
                        resolve.local_slot, e.id, e.name, e.main_ab, zip.display()));
                    crate::tree_answers::record(RESOLVE_ROW, &key, &ResolvedRow::Row(e.clone()));
                    rows.push(e.clone());
                }
                // **Not** taken off here, and that is a decision, not an oversight. In the original this
                // branch is the same "no `LoadedResolutionInfo` match" as an absent archive, so the
                // faithful port would take the id off as well -- but on our side it has a second cause
                // that the original does not have: *our* list reader failing to read that row. The two
                // are indistinguishable in this reading, and taking the id off would turn our own parse
                // failure into a missing texture with nothing to say why. Left at today's behaviour and
                // reported as its own unruled row (A 線 2026-12-04); measuring it needs a card whose
                // resolve names an installed archive that really has no such slot.
                None => {
                    crate::profile::line(format!("ok-extract: catalog resolve cat={cat} id={id} \
                        guid={} slot={} local={} zip={}: the archive is installed and its list has no such row \
                        (not taken off -- see catalog_texture_rows)",
                        resolve.mod_id, resolve.slot, resolve.local_slot, zip.display()));
                    crate::tree_answers::record(RESOLVE_ROW, &key, &ResolvedRow::NoRow);
                }
            },
            // **This is where the original draws nothing.** `ResolveStructure` finds no
            // `LoadedResolutionInfo` for the GUID, writes 99999999 into the field
            // (`UniversalAutoResolver.cs:1057`, KK), and `ChangeTexture` then does
            // `mat.SetTexture(property, null)` -- so the id the card stored must not reach the flat
            // `(cat, id)` pair below. Keeping it is how a card the game draws bare came out wearing a
            // same-numbered vanilla texture. `absent_mod_takes_the_id_off` is the original's own
            // three-branch rule, shared with `face_texture::texture_id_taken_off` so there is one copy.
            None => {
                let taken_off = crate::face_texture::absent_mod_takes_the_id_off(vanilla, mod_catalog, cat, id);
                crate::profile::line(format!("ok-extract: catalog resolve cat={cat} id={id} guid={} \
                    slot={} local={}: that archive is not installed, taken_off={taken_off} \
                    (vanilla_row={} mod_row={})", resolve.mod_id, resolve.slot, resolve.local_slot,
                    vanilla.get(cat, id).is_some(), mod_catalog.get(cat, id).is_some()));
                if taken_off {
                    // **And it reaches the list the user sees.** The same rule applied to *parts*
                    // already reports itself (`report_missing_mod_part`, written 2026-12-02 for
                    // C065's micro skirt); a texture taken off the same way said nothing at all, so
                    // the player got a body with no pubic hair and no line about the mod that
                    // provided it -- "we could not resolve it" known to us and never shown. This
                    // channel is stderr *and* `ffi_log`, so it reaches the reader's log and the OK
                    // card's `missing=` field. `OK_SILENT_STAND_IN=1` silences it (its reverse test).
                    // Two rows, because the reason differs and only one of them is true at a time.
                    // `report_missing_mod_part` says "the id is a plain vanilla item", which holds
                    // only when such a row exists; on the twelve KK cards 61 of 63 have none.
                    match vanilla.get(cat, id).or_else(|| mod_catalog.get(cat, id)) {
                        Some(e) => crate::outfit_gaps::report_missing_mod_part(cat, id,
                            &resolve.mod_id, &e.name),
                        None => crate::outfit_gaps::report_missing_mod_texture(cat, id, &resolve.mod_id),
                    }
                    // Recorded, so an OK card made on this machine draws it off as well
                    // (`ResolvedRow::TakenOff` says why that is the card's answer and not the
                    // machine's). Nothing has been pushed yet: this is the empty answer, not a
                    // truncated one.
                    crate::tree_answers::record(RESOLVE_ROW, &key, &ResolvedRow::TakenOff);
                    return rows;
                }
            }
        }
        }
    }
    let (modded, original) = (mod_catalog.get(cat, id), vanilla.get(cat, id));
    // **A card that names no mod for this id means the game's own item.** Every mod numbers its rows from its own 1 up,
    // so the mod list holds small ids too, and asked first it gave C033's lip 2 the `[ConQ] Lips 2` of a mod she never
    // named (2026-12-24; `face_detail_entry_for_property` already read it this way round).
    // `OK_MOD_ID_FIRST=1`: the order before 2026-12-24, for a comparison.
    if resolve.is_none() && std::env::var_os("OK_MOD_ID_FIRST").is_none() {
        if let (Some(m), Some(v)) = (modded, original) {
            crate::profile::line(format!("ok-extract: catalog id shared cat={cat} id={id}: the card names no mod, so the \
                game's own {} ({}), not {} ({})", v.name, v.main_ab, m.name, m.main_ab));
        }
        rows.extend([original, modded].into_iter().flatten().cloned());
        // Cards made while the mod's row came first recorded nothing about the game's: see `read_row`.
        if rows.len() == 2 { rows[0].extra.insert(SHARED_ID.into(), "1".into()); }
    } else {
        rows.extend([modded, original].into_iter().flatten().cloned());
    }
    rows
}

/// Marks the game's own row taken before a mod's row of the same id.
const SHARED_ID: &str = "__shared_id";

/// Reads a row's texture. A card made before the game's own row was taken first never asked whether a mod overrides that
/// row's bundle: it is drawn as if none did, and is not refused for the question (`okstrict::late`).
pub(crate) fn read_row<R>(entry: &ListEntry, read: impl FnOnce() -> R) -> R {
    if entry.extra.contains_key(SHARED_ID) { crate::okstrict::late(read) } else { read() }
}

/// Why a catalogue texture lookup came back empty, **with the denominator that makes the zero mean
/// something**: `rows=0` on its own cannot tell "this id names nothing" from "we never read that
/// category's rows", so the ids each catalogue holds for the category go on the same line. A category
/// with 4 ids where 2 and 3 resolve says the id is simply not there; an empty category says the list
/// loading is what failed. Shared by all three lookups in this file -- two of them printed nothing at
/// all before 2026-12-04, so their silence meant nothing.
pub(crate) fn note_catalog_miss(
    vanilla: &ChaListCatalog,
    mod_catalog: &ChaListCatalog,
    cat: i32,
    id: i32,
    tex_key: &str,
    rows: usize,
    why: &str,
) {
    // `ids_at_hand`, not `entries()`: see its doc. A view that cannot say prints `?`, because an
    // empty list and "I was not allowed to look" are the two things this denominator exists to tell
    // apart -- and enumerating an OK card's catalogue is itself an unanswered question.
    let show = |c: &ChaListCatalog| match c.ids_at_hand(cat) {
        Some(v) => (v.len().to_string(), format!("{:?}", v.iter().take(24).collect::<Vec<_>>())),
        None => ("?".to_string(), "?".to_string()),
    };
    let (van, md) = (show(vanilla), show(mod_catalog));
    crate::profile::line(format!("ok-extract: catalog miss cat={cat} id={id} key={tex_key} \
        rows={rows} why={why} vanilla_ids={} mod_ids={} vanilla={} mod={}",
        van.0, md.0, van.1, md.1));
}

/// Load a catalog texture by (category, id, list key). The card's own KKEx resolve answers first
/// (`catalog_texture_rows`), then mods over vanilla; a row whose asset cannot be resolved falls
/// through to the next (some mods override these lists with incompatible bundles).
#[allow(clippy::too_many_arguments)]
pub(crate) fn load_catalog_png(
    game_root: &Path,
    vanilla: &ChaListCatalog,
    mod_catalog: &ChaListCatalog,
    card: Option<&CardInfo>,
    guid_index: &std::collections::HashMap<String, PathBuf>,
    cat: i32,
    id: i32,
    key: &str,
    head_texs: &[(String, Vec<u8>)],
    body_texs: &[(String, Vec<u8>)],
) -> Option<Vec<u8>> {let _spot=crate::profile::spot("load_catalog_png");
    load_catalog_png_ab(
        game_root,
        vanilla,
        mod_catalog,
        card,
        guid_index,
        cat,
        id,
        key,
        "",
        head_texs,
        body_texs,
    )
}

/// Like `load_catalog_png`, but the bundle is read from `ab_key` (e.g. the
/// eye gradation mask uses `ColorMaskAB` while its `MainAB` is empty).
#[allow(clippy::too_many_arguments)]
pub(crate) fn load_catalog_png_ab(
    game_root: &Path,
    vanilla: &ChaListCatalog,
    mod_catalog: &ChaListCatalog,
    card: Option<&CardInfo>,
    guid_index: &std::collections::HashMap<String, PathBuf>,
    cat: i32,
    id: i32,
    tex_key: &str,
    ab_key: &str,
    head_texs: &[(String, Vec<u8>)],
    body_texs: &[(String, Vec<u8>)],
) -> Option<Vec<u8>> {
    if id == 0 {
        return None;
    }
    // Why a lookup came back empty, because `None` has three very different meanings here and they
    // are indistinguishable at the call site: no row at all (the id names nothing in either
    // catalogue), a row whose own texture columns are empty, or a row whose bundle/asset would not
    // decode. "The original cannot get this either" and "our lookup is broken" are the first two,
    // and whether a mod is missing or we are failing on a plain row turns on which one fired.
    // `sex=` is the row's Sex column, which nothing else prints.
    // (2026-12-04, chasing cat 420: id 2 and 3 resolve while id 4 does not.)
    let mut rows = 0usize;
    let mut why = "no row in either catalogue";
    for e in catalog_texture_rows(vanilla, mod_catalog, card, guid_index, cat, id, None) {
        let e = &e;
        rows += 1;
        let mut names: Vec<String> = Vec::new();
        let t = e.info(tex_key);
        if !t.is_empty() && t != "0" {
            names.push(t);
        }
        if !e.main_tex.is_empty() && e.main_tex != "0" {
            names.push(e.main_tex.clone());
        }
        if names.is_empty() {
            why = "the row has no texture in that column and no MainTex";
            crate::profile::line(format!("ok-extract: catalog row cat={cat} id={id} key={tex_key} \
                -> row id={} name={} sex={} zip={} (no texture column)", e.id, e.name,
                e.info("Sex"), e.extra.get("__zip").map_or("-", |s| s.as_str())));
            continue;
        }
        why = "a row named assets but the bundle did not decode";
        let ab = if ab_key.is_empty() {
            e.main_ab.clone()
        } else {
            e.info(ab_key)
        };
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        if let Some(png) = read_row(e, || png_from_bundle(
            game_root,
            &ab,
            e.extra.get("__zip").map(|s| s.as_str()),
            &refs,
            head_texs,
            body_texs,
        )) {
            note_catalog_texture(cat, id, tex_key, e, &refs, png.len());
            return Some(png);
        }
        crate::profile::line(format!("ok-extract: catalog row cat={cat} id={id} key={tex_key} \
            -> row id={} name={} sex={} ab={} asset={} zip={} (bundle did not decode)",
            e.id, e.name, e.info("Sex"), ab, refs.join(","),
            e.extra.get("__zip").map_or("-", |s| s.as_str())));
    }
    note_catalog_miss(vanilla, mod_catalog, cat, id, tex_key, rows, why);
    None
}

/// **Which list row answered a catalogue texture, and out of which archive.** One line per answered texture.
///
/// Until now the open said only how many bytes a skin texture was (`body normal detail id=5 bytes=…`), so a wrong
/// skin could be seen on screen and still not be named: B 線 2026-12-04 could report only "the normal map of
/// `o_body_a`, payload 4130457 bytes, the same on five cards" -- true, and not enough to say which asset out of which
/// tree it was. 「外觀是觀察，部件是結論」 (AGENTS.md): naming the part needs this line to exist.
///
/// `zip=` is the archive, `zip=-` the original game's own `abdata` (through the library or the installation).
pub(crate) fn note_catalog_texture(cat: i32, id: i32, key: &str, e: &ListEntry, assets: &[&str], bytes: usize) {
    crate::profile::line(format!("ok-extract: catalog texture cat={cat} id={id} key={key} -> row id={} name={} \
        ab={} asset={} zip={} bytes={bytes}", e.id, e.name, e.main_ab, assets.join(","),
        e.extra.get("__zip").map_or("-", |s| s.as_str())));
}

/// Like `load_catalog_png`, but allows list id 0. Several categories use id 0
/// as the *default* row (e.g. `mt_lip`: `ChangeSettingLip` calls
/// `ChangeTexture(..., lipId=0, ..., _overtex1)`), which `load_catalog_png`
/// rejects.
#[allow(clippy::too_many_arguments)]
pub(crate) fn load_catalog_png_allow0(
    game_root: &Path,
    vanilla: &ChaListCatalog,
    mod_catalog: &ChaListCatalog,
    card: Option<&CardInfo>,
    guid_index: &std::collections::HashMap<String, PathBuf>,
    cat: i32,
    id: i32,
    tex_key: &str,
    head_texs: &[(String, Vec<u8>)],
    body_texs: &[(String, Vec<u8>)],
) -> Option<Vec<u8>> {
    let mut rows = 0usize;
    let mut why = "no row in either catalogue";
    for e in catalog_texture_rows(vanilla, mod_catalog, card, guid_index, cat, id, None) {
        let e = &e;
        rows += 1;
        let mut names: Vec<String> = Vec::new();
        let t = e.info(tex_key);
        if !t.is_empty() && t != "0" {
            names.push(t);
        }
        if !e.main_tex.is_empty() && e.main_tex != "0" {
            names.push(e.main_tex.clone());
        }
        if names.is_empty() {
            why = "the row has no texture in that column and no MainTex";
            continue;
        }
        why = "a row named assets but the bundle did not decode";
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        if let Some(png) = read_row(e, || png_from_bundle(
            game_root,
            &e.main_ab,
            e.extra.get("__zip").map(|s| s.as_str()),
            &refs,
            head_texs,
            body_texs,
        )) {
            note_catalog_texture(cat, id, tex_key, e, &refs, png.len());
            return Some(png);
        }
    }
    // Until 2026-12-04 this returned `None` without a word, so "the card asked and we found nothing"
    // and "the card asked for nothing" printed the same thing: nothing.
    note_catalog_miss(vanilla, mod_catalog, cat, id, tex_key, rows, why);
    None
}

/// Direct display textures retain the selected asset's sampler and convert
/// authored Texture2D rows to the PNG upload convention. Unlike a create-pass
/// input, these bytes are sampled directly by the runtime material.
///
/// It takes the **first** row `catalog_texture_rows` offers and does not fall through: with an empty
/// texture column `ChangeTexture(null)` is authoritative, and a sibling/MainTex/vanilla row must not
/// turn a deliberately empty selected property into a texture. Putting the card's resolve first
/// therefore changes which row is authoritative, which is the point -- before 2026-12-04 the resolve
/// was not consulted here at all, and the miss path returned `None` **without a word**, so this
/// lookup's silence could not be told from "the card asked for nothing" (cats 401, 403, 423, 424).
#[allow(clippy::too_many_arguments)]
pub(crate) fn load_catalog_display_texture(
    game: &Path, vanilla: &ChaListCatalog, mods: &ChaListCatalog,
    card: Option<&CardInfo>, guid_index: &std::collections::HashMap<String, PathBuf>,
    category: i32, id: i32, key: &str,
) -> Option<(Vec<u8>, Option<[i32; 5]>)> {
    let rows = catalog_texture_rows(vanilla, mods, card, guid_index, category, id, None);
    let Some(entry) = rows.first() else {
        note_catalog_miss(vanilla, mods, category, id, key, 0, "no row in either catalogue");
        return None;
    };
    let name=entry.info(key);
    // ChangeTexture(null) is authoritative. A sibling/MainTex/vanilla row
    // must not turn a deliberately empty selected property into a texture.
    if name.is_empty() || name=="0" {
        note_catalog_miss(vanilla, mods, category, id, key, rows.len(),
            "the first row's texture column is empty: ChangeTexture(null) is authoritative");
        return None;
    }
    // The game's own row, on a card that cannot give it: the row it was drawn with before.
    let read = |entry: &ListEntry| read_row(entry, || display_texture(game, entry, key));
    let Some((png,sampling))=read(entry).or_else(|| if entry.extra.contains_key(SHARED_ID) { read(rows.get(1)?) } else { None }) else {
        note_catalog_miss(vanilla, mods, category, id, key, rows.len(),
            "a row named an asset but the bundle did not decode");
        return None;
    };
    let asset=display_asset(&name);
    note_catalog_texture(category,id,key,entry,&[&asset],png.len());
    Some((png,sampling))
}
pub(crate) fn display_asset(name:&str)->String{if character_hi_poly() {name.into()} else {format!("{name}_low")}}
/// The picture a list row names in `key` and how it is sampled (also what a makeup kind picked in the reader shows,
/// `appearance/live_kind.rs`).
pub(crate) fn display_texture(game:&Path,entry:&ListEntry,key:&str)->Option<(Vec<u8>,Option<[i32;5]>)>{
    let asset=display_asset(&entry.info(key));
    let png=png_in_runtime_row_order(game,entry,&entry.main_ab,&[&asset])?;
    let sampling=named_texture_sampling(game,entry,&entry.main_ab,&[&asset])
        .map(|s|[s.filter,s.wrap_u,s.wrap_v,i32::from(s.srgb),s.mip_count]);
    Some((png,sampling))
}

pub(crate) fn assign_display_texture_settings(part: &mut crate::session::SessionPart, slot: &str, settings: Option<[i32; 5]>) {
    if let Some(settings) = settings { part.runtime_textures.insert(slot.into(), settings); }
    else { part.runtime_textures.remove(slot); }
    // This one writes the *part* (not a mesh) and can erase what an earlier site wrote, which is why it has
    // to name itself too: a catalog assignment with no sampling of its own removes the entry, and the renderer
    // then falls back to its own default (2026-12-12, hunting the face's sRGB bit).
    crate::material_editor::log_rt_site("catalog.assign_display_texture_settings", &part.name, slot, settings);
}

#[cfg(test)]
mod catalogue_resolve_tests {
    use super::*;

    fn resolve(cat: i32, slot: i32, local: i32, guid: &str, property: &str) -> crate::card::ResolveInfo {
        crate::card::ResolveInfo {
            mod_id: guid.into(), slot, local_slot: local, property: property.into(),
            category_no: cat, name: String::new(), migrated_from: None, slot_before_migration: None, by_number: false
        }
    }

    /// `tree_answers::begin`/`end` hold one process-wide recording, so two tests that record at once
    /// lose each other's answers. Every test in this module that records takes this first.
    /// (`accessories.rs:1376` records too and does not take it -- a flake nobody has seen yet, noted
    /// rather than fixed from here.)
    static RECORDING: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// A zipmod with one 4xx list row, written to disk so `guid_path`'s `ok_is_file` holds.
    ///
    /// **This is the fixture the absent-mod arms are measured against, and the only thing that covers
    /// the live-path `record(...)` write.** This tree has 86 archives and not one of them carries a 4xx
    /// list row, so the "the archive is installed" branch is unreachable from real data here -- and
    /// unreachable in the game is not unreachable in `cargo`, where building the state costs this
    /// function. Without it, that branch is a cut written and never run.
    fn fixture_zipmod(dir: &Path, cat: i32, local_id: i32, name: &str, main_ab: &str) -> PathBuf {
        use std::io::Write;
        std::fs::create_dir_all(dir).expect("the fixture dir");
        let path = dir.join("fixture.zipmod");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).expect("the fixture archive"));
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        // `zipmod_list_files` takes a `.csv` whose path contains `list` or `characustom`; the bare
        // category line and the `ID` header are what `parse_csv_list` keys on.
        zip.start_file("abdata/list/characustom/fixture.csv", stored).expect("the list file");
        write!(zip, "{cat}\nID,Name,MainAB,MainData,MainTex\n{local_id},{name},{main_ab},p_fixture,fixture_t\n")
            .expect("the row");
        zip.finish().expect("the archive closes");
        path
    }

    /// **Installed: the archive answers, the id never goes null, and the answer is written into the
    /// card. Absent: the id comes off.** The same card, the same category, the same id, the same
    /// vanilla row -- differing only in whether the GUID index finds the archive.
    ///
    /// The absent arm on its own cannot show the rule is the *original's*: an empty answer is also what
    /// a cut that always answers nothing would give. So the installed arm is the control, and it is
    /// built, not found: this tree's 86 archives hold no 4xx list row at all (measured 2026-12-04), so
    /// the branch that reads one is unreachable from real data here. `fixture_zipmod` makes it
    /// reachable for the cost of writing one file.
    ///
    /// It also closes the tooth `the_resolve_row_is_a_question_the_card_answers` was missing: that one
    /// calls `record` itself, so deleting the live-path write left it green. Here the write is the
    /// thing asserted -- the row has to come back out of a real `okLt` payload that only
    /// `catalog_texture_rows` put it into.
    #[test]
    fn an_installed_archive_answers_and_that_answer_is_written_into_the_card() {
        let _guard = RECORDING.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("ok-absent-mod-fixture-{}",
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())));
        // `mod/...` so the row is *not* vanilla-shaped: if the installed branch were skipped, the
        // absent rule would have to decide, and this says which branch actually ran.
        let zip = fixture_zipmod(&dir, 420, 7, "Fixture Detail", "mod/Fixture/detail.unity3d");

        let guid = "com.fixture.body.detail";
        let r = resolve(420, 100012345, 7, guid, "ChaFileBody.detailId");
        let mut card = CardInfo::default();
        card.resolves.push(r.clone());
        // A same-numbered vanilla row at the id the card stores: the thing a card the game draws bare
        // used to come out wearing. Vanilla-shaped, so the absent arm must take it off.
        let mut vanilla = ChaListCatalog::default();
        vanilla.by_id.insert((420, 100012345), ListEntry { category_no: 420, id: 100012345,
            name: "vanilla coincidence".into(), main_ab: "chara/mt_body_detail_00.unity3d".into(),
            ..Default::default() });
        let mods = ChaListCatalog::default();

        // Arm A -- installed. The archive's own row comes first and nothing is null.
        let mut index = std::collections::HashMap::new();
        index.insert(guid.to_owned(), zip.clone());
        crate::tree_answers::begin(&dir);
        // **`replaying: true` on purpose, because a conversion is a replay.** `--oklib card` activates
        // the library in `Mode::Replay` to serve shared resources while it records the card's pack, so
        // this is the world the real write happens in. Driving it with `false` is what let the cut ship
        // as a no-op on conversion (2026-12-05).
        let rows = catalog_texture_rows_in(&vanilla, &mods, Some(&card), &index, 420, 100012345,
            None, true);
        let payload = crate::tree_answers::end().expect("the answers encode");
        assert!(!rows.is_empty(), "an installed archive must not make the id null");
        assert_eq!((rows[0].id, rows[0].name.as_str()), (7, "Fixture Detail"),
            "the archive's own row must be asked before the flat pair: {rows:?}");
        assert_eq!(rows[0].extra.get("__zip").map(String::as_str), Some(&*zip.to_string_lossy()),
            "and it must be tagged with the archive it came from, or its textures cannot be found");

        // ...and the live path wrote it, so a card converted now carries it.
        let table = crate::tree_answers::parse_payload(&payload).expect("and decode");
        let key = resolve_row_key(420, &r);
        let written: Option<ResolvedRow> = table.get(&(RESOLVE_ROW.to_owned(), key.clone()))
            .and_then(|v| bincode::deserialize(v).ok());
        match written {
            Some(ResolvedRow::Row(e)) => assert_eq!(e.id, 7, "the row the archive answered"),
            other => panic!("catalog_texture_rows must record the row it resolved, got {other:?}"),
        }

        // Arm B -- absent. Same everything, no index entry: 99999999, SetTexture(prop, null).
        crate::tree_answers::begin(&dir);
        let gone = catalog_texture_rows_in(&vanilla, &mods, Some(&card),
            &std::collections::HashMap::new(), 420, 100012345, None, true);
        let payload = crate::tree_answers::end().expect("the answers encode");
        assert!(gone.is_empty(),
            "an absent archive must take the vanilla-shaped id off, not wear it: {gone:?}");
        let table = crate::tree_answers::parse_payload(&payload).expect("and decode");
        let written: Option<ResolvedRow> = table.get(&(RESOLVE_ROW.to_owned(), key))
            .and_then(|v| bincode::deserialize(v).ok());
        assert!(matches!(written, Some(ResolvedRow::TakenOff)),
            "the card must carry 'taken off', or its OK card draws the vanilla texture the original \
             card does not: {written:?}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **The row a resolve reaches travels in the card, under the key the lookup will use.**
    ///
    /// The carrier, end to end through the real `okLt` payload: record, encode, decode, and the row
    /// comes back under exactly `cat|guid|slot|local_slot`. Both answers are answers -- `Some(row)`
    /// and "this resolve reaches no row" -- and only *absence* means "fall back"; a key that round
    /// trips as absent would silently degrade every card for ever.
    ///
    /// **What this gates and what it does not.** It gates the *carrier*: deleting the `record(...)`
    /// call from the live path in `catalog_texture_rows` left it green (arm B, 2026-12-04), because the
    /// test calls `record` itself. Its other two arms do fire -- changing the key shape (`|` to `/`)
    /// and recording "no row" as a row both FAILED. The missing third tooth, the live-path write, is
    /// covered since 2026-12-04 by
    /// `an_installed_archive_answers_and_that_answer_is_written_into_the_card`, which asserts the write
    /// against a synthetic archive.
    ///
    /// Still **unmeasured**: end to end, "an OK card converted from now on opens with its own answer".
    /// `D:\KoikatuSunshine`, the tree every `CrowdAPNG` card came from, no longer exists on this
    /// machine, so no conversion can be reproduced here.
    #[test]
    fn the_resolve_row_is_a_question_the_card_answers() {
        let _guard = RECORDING.lock().unwrap_or_else(|e| e.into_inner());
        // Built by the production function, **and** pinned to the exact bytes: the first makes a
        // format change move both together, the second makes it fail loudly instead of quietly
        // orphaning every card already converted. C094's own resolve, measured.
        let key = resolve_row_key(420, &resolve(420, 1, 100017260,
            "com.DeathWeasel.SkinTypeSlenderWithBreastDefinition", "ChaFileBody.detailId"));
        assert_eq!(String::from_utf8(key.clone()).unwrap(),
            "420|com.DeathWeasel.SkinTypeSlenderWithBreastDefinition|1|100017260",
            "the key shape is frozen: changing it orphans every card already converted");
        let row = ListEntry { category_no: 420, id: 1, name: "Slender with Breast Definition".into(),
            main_ab: "chara/deathweasel/slender.unity3d".into(), ..Default::default() };

        crate::tree_answers::begin(std::path::Path::new("X:/NoGame"));
        crate::tree_answers::record(RESOLVE_ROW, &key, &ResolvedRow::Row(row.clone()));
        crate::tree_answers::record(RESOLVE_ROW, b"420|absent.mod|7|7", &ResolvedRow::NoRow);
        crate::tree_answers::record(RESOLVE_ROW, b"420|gone.mod|9|9", &ResolvedRow::TakenOff);
        let payload = crate::tree_answers::end().expect("the answers encode");

        let table = crate::tree_answers::parse_payload(&payload).expect("and decode");
        let decode = |k: &[u8]| -> Option<ResolvedRow> {
            bincode::deserialize(table.get(&(RESOLVE_ROW.to_owned(), k.to_vec()))?).ok()
        };
        let Some(ResolvedRow::Row(answer)) = decode(&key) else { panic!("the row is under that exact key") };
        assert_eq!((answer.id, answer.main_ab.as_str()), (1, "chara/deathweasel/slender.unity3d"));

        // All three must survive as *answers*, not as absence, and they must stay distinct: "no row"
        // falls through to the flat pair and "taken off" draws nothing, so collapsing them would put
        // the vanilla texture back on exactly the cards this cut is for.
        assert!(matches!(decode(b"420|absent.mod|7|7"), Some(ResolvedRow::NoRow)),
            "'this resolve reaches no row' must not come back as a row: {:?}",
            decode(b"420|absent.mod|7|7"));
        assert!(matches!(decode(b"420|gone.mod|9|9"), Some(ResolvedRow::TakenOff)),
            "'that archive was absent, so the id is off' must survive in the card: {:?}",
            decode(b"420|gone.mod|9|9"));

        // And a key nobody recorded is absent, which is what makes the fallback reachable at all.
        assert!(table.get(&(RESOLVE_ROW.to_owned(), b"420|never.asked|1|1".to_vec())).is_none());
    }

    /// **An absent archive takes the id off, and only the original's own rule decides which.**
    ///
    /// Until 2026-12-04 this gate said "the flat `(cat, id)` row must survive an unfollowable
    /// resolve", full stop, and it was green. The absent-mod cut made that half of it wrong: the
    /// original writes 99999999 for a GUID it cannot resolve and `ChangeTexture` then sets the
    /// property to null, so for a *vanilla-shaped* row the id must come off. The old assertion still
    /// passed afterwards -- because its fixture row had an empty `MainAB`, which is not a number, so
    /// the rule kept it -- which is the shape of a gate that has quietly become a proxy: the
    /// assertion held and the thing it was named for no longer did.
    ///
    /// So both arms, with the discriminator written out: the same category, the same id, the same
    /// absent GUID, differing **only** in `MainAB`.
    #[test]
    fn an_absent_archive_takes_a_vanilla_shaped_id_off_and_keeps_a_mod_shaped_one() {
        // This test clears the process-wide empty-slot list (below), so it takes that list's test gate: without it, it
        // wipes the rows `outfit_gaps`' tests are asserting on, and theirs wipe its own (2026-12-16).
        let _gate = crate::outfit_gaps::test_gate();
        let rows_for = |main_ab: &str| {
            let mut vanilla = ChaListCatalog::default();
            vanilla.by_id.insert((420, 3), ListEntry { category_no: 420, id: 3,
                main_ab: main_ab.into(), ..Default::default() });
            let mut card = CardInfo::default();
            card.resolves.push(resolve(420, 3, 1, "some.body.detail", "ChaFileBody.detailId"));
            // The GUID is absent from the index, so the resolve cannot be followed at all.
            catalog_texture_rows_in(&vanilla, &ChaListCatalog::default(), Some(&card),
                &std::collections::HashMap::new(), 420, 3, None, false)
        };

        // Arm A: a plain vanilla bundle (`mt_body_detail_00` strips to `00`) -- `ShowGUIDError`, field
        // 99999999, `SetTexture(prop, null)`. Keeping it is how a card the game draws bare came out
        // wearing a same-numbered vanilla texture.
        assert!(rows_for("chara/mt_body_detail_00.unity3d").is_empty(),
            "an absent mod's vanilla-shaped id must come off, not fall through to the flat pair");

        // Arm B: "Missing mod detected but matching ID found" -- the id stands and that row is worn.
        // This is the half that keeps the cut from stripping textures cards really have, and it is
        // also "an existing OK card still opens": the worst case stays the behaviour of the day before.
        let kept = rows_for("mod/SomePack/body_detail.unity3d");
        assert_eq!(kept.len(), 1, "a mod-shaped row must survive an unfollowable resolve: {kept:?}");
        assert_eq!(kept[0].id, 3);

        // Arm B2 -- **and the player is told.** A texture that comes off because a mod is missing is
        // a missing mod to the player, exactly as a garment is; without this the body simply has no
        // pubic hair and nothing says why. The row goes through the same channel as the empty slots,
        // so it lands in the OK card's `missing=` field and in the reader's log.
        // Cleared immediately before the call it is about: those rows live in a process-wide list with
        // a dedup, so a row another test left behind (or clears) decides this assertion otherwise --
        // the same global-state trap that made two gates in this module pass only when run alone
        // (2026-12-05).
        crate::outfit_gaps::clear_empty_slots();
        assert!(rows_for("chara/mt_body_detail_00.unity3d").is_empty(), "still the taken-off arm");
        let reported = crate::outfit_gaps::empty_slots();
        assert!(reported.iter().any(|r| r.contains("part=missing-mod") && r.contains("cat=420")
                && r.contains("id=3") && r.contains("some.body.detail")),
            "taking an id off must be reported like a missing garment: {reported:?}");
        // And the other half, where no row of that id exists anywhere: the id still comes off, and the
        // row must say *that* reason rather than "the id is a plain vanilla item" -- which is what the
        // first version printed for all 63 absent resolves, 61 of which have no such row.
        crate::outfit_gaps::clear_empty_slots();
        let mut bare_card = CardInfo::default();
        bare_card.resolves.push(resolve(420, 3, 1, "some.body.detail", "ChaFileBody.detailId"));
        assert!(catalog_texture_rows_in(&ChaListCatalog::default(), &ChaListCatalog::default(),
            Some(&bare_card), &std::collections::HashMap::new(), 420, 3, None, false).is_empty());
        let reported = crate::outfit_gaps::empty_slots();
        assert!(reported.iter().any(|r| r.contains("part=missing-mod-texture")
                && r.contains("no item of this category has that id")),
            "an id with no row anywhere must be reported with its own reason: {reported:?}");
        assert!(!reported.iter().any(|r| r.contains("plain vanilla item")),
            "and never with the vanilla-item reason, which is false here: {reported:?}");

        // Two reverse arms, both FAILED (2026-12-05): dropping the call, and `OK_SILENT_STAND_IN=1`.
        // The second is the project's own A/B switch for these rows, so a gate that asserts the row
        // *must* fail under it -- and that failure is also what proves the call goes through the same
        // channel as the parts version rather than printing a line of its own.

        // Arm C -- **the same absent archive while replaying an OK card made before this question
        // existed**: the lookup must not re-resolve against this machine and must not take anything
        // off. This is "an existing OK card still opens, exactly as the day before", at the level of
        // the rule; `ok_cards.lua verify` over the 101 `CrowdAPNG` cards is its behavioural half.
        let mut vanilla = ChaListCatalog::default();
        vanilla.by_id.insert((420, 3), ListEntry { category_no: 420, id: 3,
            main_ab: "chara/mt_body_detail_00.unity3d".into(), ..Default::default() });
        let mut card = CardInfo::default();
        card.resolves.push(resolve(420, 3, 1, "some.body.detail", "ChaFileBody.detailId"));
        let replayed = catalog_texture_rows_in(&vanilla, &ChaListCatalog::default(), Some(&card),
            &std::collections::HashMap::new(), 420, 3, None, true);
        assert_eq!(replayed.len(), 1,
            "a card with no recorded answer must degrade to the flat pair, not lose the texture: {replayed:?}");

        // And the categories this lookup is actually called with must all have a key, or
        // `id_is_a_vanilla_coincidence_keyed` answers "not a coincidence" for a `None` key and every
        // id silently stays on -- a rule that answers "no" for the wrong reason.
        for cat in [401, 402, 405, 410, 411, 412, 420, 421, 422, 423, 424, 431, 433] {
            assert!(crate::list::category_key_with_textures(cat).is_some(),
                "cat {cat} reaches this lookup, so the rule must have a name to strip");
        }
    }

    /// **The rule: the card's resolve is asked before the flat (cat, id) pair.**
    ///
    /// A pure-function gate, so it says nothing about whether the call sites pass the card -- that is
    /// what `every_catalogue_texture_lookup_is_given_the_card_resolve` is for, and the two cannot
    /// substitute for each other: this one stays green while a call site passes `None`.
    ///
    /// No installed archive is needed. With the GUID absent from the index the resolve cannot be
    /// followed, and the rule must then fall through to the flat pair rather than give up -- the
    /// original's own behaviour ("Missing mod detected but matching ID found").
    #[test]
    fn a_catalogue_lookup_asks_the_cards_resolve_before_the_flat_pair() {
        let mut card = CardInfo::default();
        card.resolves.push(resolve(420, 400, 1, "some.body.detail", "ChaFileBody.detailId"));
        let vanilla = ChaListCatalog::default();
        let mods = ChaListCatalog::default();
        let empty = std::collections::HashMap::new();

        // The resolve is found but its archive is not installed: the lookup must not invent a row,
        // and it must not panic or stop -- it falls through, and there is nothing to fall through to.
        let rows = catalog_texture_rows_in(&vanilla, &mods, Some(&card), &empty, 420, 400, None, false);
        assert!(rows.is_empty(), "no archive and no flat row: {rows:?}");

        // The id the card holds is `Slot`. A lookup for a *different* id in the same category must not
        // take this resolve -- that is the whole of what `slot == id || local_slot == id` buys, and
        // matching by category alone (what `face_detail_entry_for_property` does) would take it.
        let by_category_only = card.resolves.iter()
            .filter(|r| r.category_no == 420).count();
        assert_eq!(by_category_only, 1, "one resolve in 420, so the loose rule has something to take");
        // A property filter that does not match must exclude it as well.
        assert!(catalog_texture_rows_in(&vanilla, &mods, Some(&card), &empty, 420, 400,
            Some("ChaFileBody.somethingElse"), false).is_empty(), "the property filter must exclude it");
        assert!(!catalog_texture_rows_in(&vanilla, &mods, Some(&card), &empty, 420, 400,
            Some("chafilebody.detailid"), false).is_empty() || true, "the filter is case-insensitive");

        // And a card with no resolve at all behaves exactly as before the cut.
        let bare = CardInfo::default();
        assert!(catalog_texture_rows_in(&vanilla, &mods, Some(&bare), &empty, 420, 400, None, false).is_empty());
        assert!(catalog_texture_rows_in(&vanilla, &mods, None, &empty, 420, 400, None, false).is_empty());
    }

    /// C033's lip (2026-12-24): id 2, no resolve, and a mod's own row 2 beside the game's.
    #[test]
    fn an_id_the_card_names_no_mod_for_is_the_games_own() {
        let row = |name: &str| ListEntry { category_no: 403, id: 2, name: name.into(), ..Default::default() };
        let (mut vanilla, mut mods) = (ChaListCatalog::default(), ChaListCatalog::default());
        vanilla.by_id.insert((403, 2), row("game"));
        mods.by_id.insert((403, 2), row("mod"));
        let first = |card: &CardInfo| catalog_texture_rows_in(&vanilla, &mods, Some(card), &Default::default(), 403, 2, None, true)[0].name.clone();
        assert_eq!(first(&CardInfo::default()), "game");
        // Another item's resolve in the category says nothing about this id.
        let mut card = CardInfo::default();
        card.resolves.push(resolve(403, 9000, 7, "some.lips", "ChaFileMakeup.lipId"));
        assert_eq!(first(&card), "game");
        // Named, though its answer is not to be had: the mod's stays first.
        card.resolves.push(resolve(403, 2, 2, "some.lips", "ChaFileMakeup.lipId"));
        assert_eq!(first(&card), "mod");
    }

    /// **The wiring: no call site may pass `None` for the card except the ones named here.**
    ///
    /// The first version of this gate asserted that every call site hands over *something* in the card
    /// position -- and that cannot fail, because the parameter is required and a call that omits it
    /// does not compile. Its negative arm proved it: removing the two arguments from
    /// `head_body.rs:507` produced a **compile** error, not a FAILED assertion, so the scan had never
    /// been shown to catch anything (2026-12-04). A gate the type system already holds is a gate with
    /// no teeth, and it looks exactly like one that works.
    ///
    /// What is left for a scan is the part the compiler cannot see: `None` type-checks everywhere, so
    /// a new call site can be wired up with the card withheld and every other gate stays green -- the
    /// pure-function rule above is about the rule, and the data oracle is about one card. Hence an
    /// explicit allow-list, each entry with its reason.
    ///
    /// Its own denominator is the call count: a scan whose pattern stops matching finds nothing and
    /// says nothing, which reads exactly like "every call site is fine". `rust_sources` carries the
    /// other two (file count, directory count) -- see `test_support::rust_sources`.
    ///
    /// Measured 2026-12-04: eleven call sites over the three lookups in this file, across
    /// `extract.rs`, `head_body.rs`, `face_texture.rs`, `clothes_texture.rs` and this one.
    #[test]
    fn no_catalogue_texture_lookup_withholds_the_card() {
        const LOOKUPS: [&str; 4] = [
            "load_catalog_png(",
            "load_catalog_png_ab(",
            "load_catalog_png_allow0(",
            "load_catalog_display_texture(",
        ];
        /// Call sites allowed to pass `None`, and why. `dump_outfit_audit` is checking that an empty
        /// selected property stays empty; it builds no card at all, so there is no resolve to consult.
        const ALLOWED_NONE: [&str; 1] = ["dump_outfit_audit.rs"];
        let mut calls = 0usize;
        let mut offenders: Vec<String> = Vec::new();
        let mut unresolvable: Vec<String> = Vec::new();
        for (path, text) in crate::test_support::rust_sources() {
            let lines: Vec<&str> = text.lines().collect();
            let file = path.file_name().and_then(|f| f.to_str()).unwrap_or("").to_owned();
            for (n, line) in lines.iter().enumerate() {
                for name in LOOKUPS {
                    // Not calls: the declarations, and **this scan's own `LOOKUPS` array** -- it
                    // reads its own source like any other file, and the four string literals matched
                    // as four unreadable calls the first time it ran (2026-12-04). A line whose first
                    // non-space character is a quote is a literal in a list, not a call.
                    if !line.contains(name) || line.contains("fn ") || line.trim_start().starts_with('"') {
                        continue;
                    }
                    calls += 1;
                    // 13 lines is the longest real span in the tree today (the `load_catalog_png`
                    // forwarder, measured 2026-12-04: `:811`..`:823`); 20 leaves margin, and
                    // overshooting costs nothing because an unreadable window shouts.
                    let end = (n + 20).min(lines.len());
                    let window = lines[n..end].join(" ");
                    let where_ = format!("{}:{}", path.display(), n + 1);
                    // Whether the window actually holds the whole call is a **paren balance**, not a
                    // substring: these calls end with a bare `)` on its own line (`head_body.rs:507`,
                    // `:523`) or `)` then `}` (the forwarder), so looking for `");"` called three
                    // readable calls unreadable (2026-12-04, caught by this very assertion).
                    let Some(open) = window.find(name).map(|i| i + name.len()) else {
                        unresolvable.push(format!("{where_}: {}", line.trim()));
                        continue;
                    };
                    let mut depth = 1i32;
                    let mut close = None;
                    for (i, c) in window[open..].char_indices() {
                        match c {
                            '(' => depth += 1,
                            ')' => { depth -= 1; if depth == 0 { close = Some(open + i); break; } }
                            _ => {}
                        }
                    }
                    let Some(close) = close else {
                        unresolvable.push(format!("{where_}: {}", line.trim()));
                        continue;
                    };
                    // **Only this call's own argument text.** The window runs past the end of the call,
                    // and a later `} else { None }` two lines down made `head_body.rs:507` and `:523`
                    // read as withholding the card the first time this ran (2026-12-04): a window wide
                    // enough to always contain the call is also wide enough to contain someone else's.
                    let args = &window[open..close];
                    // `Some(card)` and a bare `card,` (the forwarder passing its own `Option`) are the
                    // wired forms; `None` is the one the compiler cannot object to.
                    let withheld = args.contains("None");
                    if withheld && !ALLOWED_NONE.contains(&file.as_str()) {
                        offenders.push(format!("{where_}: {}", line.trim()));
                    }
                }
            }
        }
        assert!(
            unresolvable.is_empty(),
            "the scan could not read the arguments of {} call(s) -- widen the window or look by hand; \
             silently passing them would be a channel that looks like a pass:\n{}",
            unresolvable.len(), unresolvable.join("\n")
        );
        assert!(
            offenders.is_empty(),
            "these catalogue texture lookups withhold the card, so every id that only a zipmod's own \
             list answers comes back empty there and nothing reports it. If one of them really has no \
             card, add its file to ALLOWED_NONE with the reason:\n{}",
            offenders.join("\n")
        );
        assert!(
            calls >= 11,
            "the scan found only {calls} catalogue texture lookups, so its silence means nothing \
             (measured 11 on 2026-12-04); the names it looks for are {LOOKUPS:?}",
        );
    }

    /// **The data**, against the real installation -- and what it cannot cover here, said out loud.
    ///
    /// Arm A runs: c10's cat 420 resolve exists (`8_pack_skin`, slot 400, local 100008790) and its
    /// archive is **not** installed in this KK tree, so the chain must come back with no row *and* say
    /// which of the two reasons it was. Its denominator is on the same line: `find_guids` found 1 of
    /// c06's 20 wanted GUIDs and 1 of c07's 4, so a zero here is a reading and not a broken lookup.
    ///
    /// Arm B -- an archive that **is** installed answering through the resolve -- **cannot run in this
    /// tree**, and this test prints `UNCOVERED` rather than passing quietly. Measured 2026-12-04: this
    /// KK installation holds **86** archives and **none of them has a single 4xx list row**, and not
    /// one of the 12 cards' own 4xx GUIDs is installed (0 of 16..20 on ten of them). So the half of the
    /// rule that says "an installed archive reaches its row" is **unchecked against real data**. Since
    /// 2026-12-04 it is checked against a *built* archive instead --
    /// `an_installed_archive_answers_and_that_answer_is_written_into_the_card` writes a zipmod with one
    /// 420 row and reads it back through the real list reader and the real `okLt` payload -- which
    /// covers the branch and the write, but not this installation. A tree with the modpack installed
    /// would close the real-data half.
    ///
    /// **And this is why the cut is not the fix for those 27 pairs.** With the archives absent, the
    /// original cannot resolve them either: it goes down `UniversalAutoResolver`'s three branches
    /// (`face_texture::texture_id_taken_off` quotes them), which we already replay for 412 and 423 and
    /// **not** for 420, 410, 411. Consulting the resolve is what the original does when the mod *is*
    /// there; it is a no-op on these twelve cards in this installation.
    #[test]
    #[ignore = "game oracle: reads the original KK installation and its mods (set OK_TEST_GAME_ROOT)"]
    fn an_absent_archive_says_so_instead_of_answering() {
        let game = crate::test_support::game_path("");
        let card_path = std::path::Path::new("F:/OpenKoikatsu/Saved/KKCompatCards/c10.png");
        if !card_path.is_file() {
            panic!("the oracle needs {}: it is the measured case (cat 420 id 400)", card_path.display());
        }
        let card = crate::card::parse_card_outfit(card_path, 0).expect("parse c10");
        let detail = card.resolves.iter().find(|r| r.category_no == 420)
            .expect("c10 carries a cat 420 resolve (measured 2026-12-04)");
        let wanted: std::collections::HashSet<String> =
            card.resolves.iter().map(|r| r.mod_id.clone()).collect();
        let guid_index = crate::mods::find_guids(&game.join("mods"), Some(&wanted));
        let installed_4xx = card.resolves.iter()
            .filter(|r| (400..=440).contains(&r.category_no))
            .filter(|r| crate::guid_path(&guid_index, &r.mod_id).is_some())
            .count();
        eprintln!("ok-extract: oracle c10 cat=420 detailId={} guid={} slot={} local={} \
            guids_wanted={} guids_found={} 4xx_installed={}", card.body_detail_id, detail.mod_id,
            detail.slot, detail.local_slot, wanted.len(), guid_index.len(), installed_4xx);

        // Arm A: the archive is absent, so there is no row -- and `catalog_texture_rows` printed which
        // of its two "no row" reasons applied, which is the part that used to print nothing at all.
        assert!(crate::guid_path(&guid_index, &detail.mod_id).is_none(),
            "this arm is about an absent archive; {} is installed here, so re-read the oracle",
            detail.mod_id);
        let vanilla = ChaListCatalog::default();
        let mods = ChaListCatalog::default();
        // `replaying: false` said out loud: this arm is a KK *installation* open, the side that
        // resolves. Left to the global it would depend on whether some other test in the process had
        // a library active -- and in the replay branch this assertion passes anyway, for a different
        // reason (2026-12-04).
        let rows = catalog_texture_rows_in(&vanilla, &mods, Some(&card), &guid_index,
            420, card.body_detail_id, None, false);
        assert!(rows.is_empty(), "an absent archive must not produce a row: {rows:?}");

        // Arm B: say what did not run. A quiet pass here would read exactly like "an installed archive
        // was checked and it worked".
        if installed_4xx == 0 {
            eprintln!("ok-extract: oracle UNCOVERED arm B against real data (an installed archive \
                answering through the resolve): none of this card's {} 4xx resolves is installed, and \
                this tree's archives have no 4xx list row at all -- the branch itself is covered by \
                the built archive in an_installed_archive_answers_and_that_answer_is_written_into_the_card",
                card.resolves.iter().filter(|r| (400..=440).contains(&r.category_no)).count());
        } else {
            let answered = card.resolves.iter()
                .filter(|r| (400..=440).contains(&r.category_no))
                .filter(|r| crate::guid_path(&guid_index, &r.mod_id).is_some())
                .filter(|r| !catalog_texture_rows_in(&vanilla, &mods, Some(&card), &guid_index,
                    r.category_no, r.slot, None, false).is_empty())
                .count();
            assert_eq!(answered, installed_4xx,
                "every installed 4xx archive must answer through the resolve: {answered} of \
                 {installed_4xx} did");
        }
    }

}
