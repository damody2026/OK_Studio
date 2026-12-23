//! Head and body parts of the open: head draw materials, head detail textures, the body texture composite and uncensor genitals.
use super::*;

pub(crate) fn head_uses_item_draw(mesh: &ExtractedMesh) -> bool {
    mesh.mat.as_ref().is_some_and(|m|
        m.shader.eq_ignore_ascii_case("Koikano/main_clothes_item")
        || m.shader.eq_ignore_ascii_case("Shader Forge/main_item"))
}

pub(crate) fn head_uses_eye_draw(mesh:&ExtractedMesh)->bool {
    mesh.mat.as_ref().is_some_and(|m| m.shader.eq_ignore_ascii_case("Koikano/main_eye")
        || m.shader.eq_ignore_ascii_case("Shader Forge/toon_eye_lod0")
        || m.shader.eq_ignore_ascii_case("KKUTSeye")
        || (m.shader.is_empty() && m.float("_KanoVerShift").is_some()
            && m.float("_rotation1").is_some() && m.slot("_overtex1").is_some()))
}

pub(crate) fn source_eye_draw(game:&Path,vanilla:&ChaListCatalog,mods:&ChaListCatalog,card:&CardInfo,
    raw:&ExtractedMesh,guid_index:&std::collections::HashMap<String,PathBuf>)
    ->Option<crate::eye_gaze::EyeDraw> {
    let mut mesh=raw.clone();
    apply_me_shader(game,Some(&card.me_shader),0,"head",None,&mut mesh);
    apply_me_floats(&card.me_float,0,"head",None,&mut mesh);
    if !head_uses_eye_draw(&mesh) {eprintln!("ok-extract: eye draw none {} shader={}",raw.name,mesh.mat.as_ref().map_or("",|m|m.shader.as_str()));return None;}
    let mat=mesh.mat.as_ref()?;
    let kind=if mat.shader.eq_ignore_ascii_case("Shader Forge/toon_eye_lod0") || mat.shader.eq_ignore_ascii_case("KKUTSeye") {2}else{1};
    let lerp=|a:f32,b:f32,t:f32|a+(b-a)*t.clamp(0.,1.);
    let color=|key:&str,default:[f32;4]|me_material_color(Some(&card.me_color),0,"head",None,&mesh,key)
        .unwrap_or(default);
    let textures=std::array::from_fn(|i| {
        let prop=if i==0 {"overtex1"} else {"overtex2"};
        me_texture(Some(&card.me_tex),0,"head",None,&mesh,prop).map(|p|p.to_vec()).or_else(|| {
            let (cat,id,key)=if i==0 {(410,card.hl_up_id,"EyeHiUpTex")} else {(411,card.hl_down_id,"EyeHiDownTex")};
            // UniversalAutoResolver pins each saved local slot to its GUID.
            // A merged mod catalog may contain the same id as a vanilla row.
            // Reuse the source face resolver and load from that entry's bundle;
            // unrelated head/body texture pools cannot supply this asset.
            // **這兩張高光是從**哪裡**解出來的**（2026-12-12）。一個「我們有 512²」的讀數
            // 不說它來自哪個來源，而那正是 2026-12-12 那一輪咬到的軸：**輸入**。
            // 同一個遊戲根、同一張原作卡，CLI 仍可能經由基礎庫的 `mods_index.db` 解出一個
            // 遊戲 `mods/` 裡**不在場**的 mod 列，而讀卡器那一側沒有 ⇒ 兩邊的 512² 與 T_black
            // 都是對的，而那不是程式缺陷。⇒ 所以把 **id ＋ 解到的那個 bundle 路徑**印在同一行：
            // 一個 `abdata/...` 是原版，一個 `.zipmod` 是 mod，而那一眼就分得出來。
            let entry=face_detail_entry(vanilla,mods,card,guid_index,cat,id)?;
            let name=entry.info(key);
            if std::env::var("OK_IRISST_FLOATS").is_ok() {
                eprintln!("ok-extract: IRISHL part={} layer={i} cat={cat} id={id} tex={name:?} \
                    main_ab={:?} main_tex={:?}", raw.name, entry.main_ab, entry.main_tex);
            }
            if name.is_empty() || name=="0" {return None;}
            png_from_list_entry(game,&entry,&[&name],&[],&[]).as_deref().and_then(flip_png_v)
        })
    });
    let right=raw.name.to_ascii_lowercase().contains("_r");
    let rotation=lerp(0.02,-0.02,card.shape_face.get(33).copied().unwrap_or(0.5))*if right {-1.}else{1.};
    // ChangeSettingEyeTilt precedes MaterialEditor. Preserve a ME float when present.
    let name=crate::card::me_mat_key(&mat.name);
    let me_rotation=card.me_float.iter().find(|((obj,coord,slot,m,p),_)|
        *obj==4 && *coord==0 && *slot==0 && *m==name && p.trim_start_matches('_').eq_ignore_ascii_case("rotation"))
        .map(|(_,v)|*v).unwrap_or(rotation);
    // Material Editor's highlight colour stands over the card's, whatever the two are: said by the lookup that draws it.
    crate::live_face::leave_highlights(card,&raw.name,["overcolor1","overcolor2"].map(|p|
        me_material_color(Some(&card.me_color),0,"head",None,&mesh,p).is_none()));
    Some(crate::eye_gaze::EyeDraw {
        kind,
        textures,colors:[color("overcolor1",card.hl_up_color),color("overcolor2",card.hl_down_color)],
        offsets:crate::eye_gaze::highlight_offsets([[card.hl_up_x,card.hl_up_y],[card.hl_down_x,card.hl_down_y]]),
        rotations:[me_rotation,mat.float("_rotation1").unwrap_or(0.5),mat.float("_rotation2").unwrap_or(0.5)],
        color:if kind==1 {color("color",mat.color("_Color").unwrap_or([1.;4]))}else{[1.;4]},
        enabled:mat.float("_isHighLight").unwrap_or(1.),
        raw_uvs:std::array::from_fn(|i| {let uv=if i==0 {&raw.uv2}else{&raw.uv3};
            if uv.len()==raw.positions.len() {uv.clone()} else {vec![[0.;2];raw.positions.len()]}}),
        texcoord_st:std::array::from_fn(|i| std::array::from_fn(|j| (kind==1).then(||mat.float(&format!("_texcoord{}_ST_{}",i+2,["x","y","z","w"][j]))).flatten()
            .unwrap_or([1.,1.,0.,0.][j]))),
        main_texcoord_st:std::array::from_fn(|j|mat.float(&format!("_texcoord_ST_{}",["x","y","z","w"][j])).unwrap_or([1.,1.,0.,0.][j])),
        sample_uvs:Vec::new(),
    })
}

/// Material identity also covers mod heads with renamed mouth submeshes.
pub(crate) fn apply_head_draw_material_overrides(card: &CardInfo, mesh: &mut ExtractedMesh) {
    let kkuts_non_detail = head_detail_source_spec(card, &mesh.name.to_ascii_lowercase()).is_none()
        && mesh.mat.as_ref().is_some_and(|m| crate::is_kkuts_shader(&m.shader) || crate::is_kkuss_shader(&m.shader));
    if !head_uses_item_draw(mesh) && !kkuts_non_detail && !mesh.mat.as_ref().is_some_and(|m|m.shader.eq_ignore_ascii_case("xukmi/MainItemPlus")) { return; }
    let native_item=kkuts_non_detail || mesh.mat.as_ref().is_some_and(|m|m.shader.eq_ignore_ascii_case("xukmi/MainItemPlus"));
    let Some(name) = mesh.mat.as_ref().map(|m| crate::card::me_mat_key(&m.name)) else { return; };
    for ((object, coord, slot, material, prop), value) in &card.me_color {
        if *object == 4 && *coord == 0 && *slot == 0 && *material == name {
            let key = if prop.starts_with('_') { prop.clone() } else { format!("_{prop}") };
            set_material_color(mesh, &key, *value);
        }
    }
    if let Some(png) = me_texture(Some(&card.me_tex), 0, "head", None, mesh, "maintex") {
        mesh.texture_png = Some(png.to_vec());
        if native_item {mark_material_editor_texture(mesh,"_MainTex");}
    }
    // Bundle masks need row canonicalization; ME PNGs already use runtime rows.
    let me_color_mask = me_texture(Some(&card.me_tex), 0, "head", None, mesh, "colormask")
        .map(|png| png.to_vec());
    if me_color_mask.is_some() {
        if native_item {mark_material_editor_texture(mesh,"_ColorMask");}
        else {mesh.runtime_textures.remove("_ColorMask");}
    }
    mesh.color_mask_png = me_color_mask.or_else(|| mesh.color_mask_png.take().map(orient_raw_mask));
    for prop in ["detailmask", "linemask", "normalmap", "normalmask", "alphamask"] {
        if let Some(png) = me_texture(Some(&card.me_tex), 0, "head", None, mesh, prop).map(|p| p.to_vec()) {
            match prop {
                "detailmask" => {
                    mesh.detail_mask_png = Some(png);
                    if native_item {mark_material_editor_texture(mesh,"_DetailMask");}
                    else {mesh.runtime_textures.remove("_DetailMask");crate::material_editor::log_rt_site("head_draw_overrides.me-detailmask.non-native",&mesh.name,"_DetailMask",None);}
                },
                "linemask" => {mesh.line_mask_png = Some(png);
                    if native_item {mark_material_editor_texture(mesh,"_LineMask");}},
                "normalmap" => {mesh.normal_map_png = Some(png);
                    if native_item {mark_material_editor_texture(mesh,"_NormalMap");}},
                "alphamask" => if native_item {mesh.alpha_mask_png=Some(png);mark_material_editor_texture(mesh,"_AlphaMask");},
                _ => mesh.normal_mask_png = Some(png),
            }
        }
    }
}

/// Unity renders slot1 of rendEyelineUp on the same last submesh as slot0.
/// Keep its independent material identity and discard the stroke RT binding.
pub(crate) fn eyeline_shadow_mesh(source:&crate::unity::ParsedBundle,stroke:&ExtractedMesh)->ExtractedMesh {
    let mut shadow=stroke.clone();shadow.name=format!("{}_kage",stroke.name);
    let from_renderer=source.renderer_material_slot(&stroke.renderer_ids,1);
    // **Whether the renderer really has a second material slot**, unconditional. This is our side of the
    // original's own gate: `UpdateEyelineShadowColor` (KK `ChaControl.cs:4140`, KKS `:4065-4073`) returns
    // early on `2 > rendEyelineUp.materials.Length`, so where there is no slot 1 the game never writes
    // `skinMainColor` and the material keeps its authored `_Color`. A kage built from the named fallback and
    // one built from slot 1 are indistinguishable downstream, and they answer that gate differently.
    // Asking the renderer for slots it does not have is **not free**: enumerating 0..6 here (to answer "is the
    // shadow material really at index 1", measured 2026-12-11: index 0 `cf_m_eyeline_00_up`, index 1
    // `cf_m_eyeline_kage`, nothing beyond, on all twelve cards) turned 13 tests red, and reverting just this
    // probe turned them green again -- a lookup for an absent slot perturbs state the suite compares. A probe
    // that reads is still a probe that runs; park such questions in a one-off run, not in the open path.
    // **Coverage, because the shape question needs it.** The reference's shadow sits above and beside the eye
    // with almost nothing below, ours is a full ring -- and the first candidate for that is "Unity's
    // `materials[1]` draws submesh 1, while we hand slot 1 the whole mesh". These numbers answer it from the
    // data instead of from the model: `submeshes=1` means there is no submesh 1 to restrict to, and Unity then
    // draws the **last** submesh again for the extra material (which is what the comment above records), so a
    // one-submesh eyeline makes that candidate impossible and the difference has to be alpha or the mesh.
    crate::profile::line(format!(
        "ok-extract: eyeline shadow slot1_from={} renderer={:?} submeshes={} ranges={:?} indices={} \
         clone_covers={}",
        if from_renderer.is_some() { "renderer" } else { "named-fallback" }, stroke.renderer_ids,
        stroke.submesh_ranges.len(), stroke.submesh_ranges, stroke.indices.len(),
        if stroke.submesh_ranges.len() <= 1 { "whole mesh (the only submesh)" } else { "whole mesh (NOT restricted to submesh 1)" }));
    shadow.mat=from_renderer
        .or_else(||source.material_named("cf_m_eyeline_kage"));
    if shadow.mat.is_none() {
        eprintln!("ok-extract: eyeline shadow material slot1 missing renderer={:?}",stroke.renderer_ids);
        shadow.mat=stroke.mat.clone().map(|mut m| {m.name="cf_m_eyeline_kage".into();m});
    }
    // **What we are clearing, and whose it is.** `shadow` is a clone of the stroke, so the texture it
    // arrives with is the *stroke's lash texture*, not the kage's -- reporting that as "the kage had a
    // texture" would be the wrong ruler for the decision made here (2026-12-12: the first version of this
    // line did exactly that and read `had_tex=yes` on every card). What decides whether this clear can be
    // wrong is the **kage material's own** `_MainTex` slot: the original's `cf_m_eyeline_kage`
    // (`toon_eyew_lod0`) ships none, which is why clearing matches it; a mod or MaterialEditor that does
    // supply one is the single case where the original would draw a texture and we would draw solid white.
    // **Every texture slot the kage material names, not just `_MainTex`.** B 線 probed the live original
    // on 2026-12-12 and read a real 512x512 `_MainTex` on `cf_m_eyeline_kage` (with `_Color`
    // 1,0.9598,0.9598,1), while this side reads none in the serialized material -- the two readings are
    // probably of different quantities (the asset vs. what the game assigns at runtime), and that question
    // should be answerable from our own log instead of by comparing across trees. Printing the whole slot
    // list also catches the case where the texture is there under another name.
    let kage_slots = shadow.mat.as_ref().map(|m| m.tex_slots.iter()
        .map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(",")).unwrap_or_default();
    // The size comes from the PNG header already in hand (bytes 16..24), **not** from a lookup: a probe in
    // the open path is not free -- enumerating renderer slots here once turned 13 tests red (see the note
    // above). So the kage slot contributes its name, and the texture we are discarding contributes its size.
    let png_size = |png: &Option<Vec<u8>>| png.as_ref().filter(|b| b.len() >= 24).map(|b| {
        let d = |o: usize| u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
        format!("{}x{}", d(16), d(20))
    }).unwrap_or_else(|| "-".to_string());
    crate::ok_log!("ok-extract: kage clearing _MainTex part={} kage_mat={} kage_own_maintex={} slots=[{}] clone_brought={} clone_size={}",
        shadow.name, shadow.mat.as_ref().map_or("-", |m| m.name.as_str()),
        shadow.mat.as_ref().and_then(|m| m.slot("_MainTex")).unwrap_or("none"),
        if kage_slots.is_empty() {"none"} else {kage_slots.as_str()},
        if shadow.texture_png.is_some() {"the stroke's"} else {"nothing"},
        png_size(&shadow.texture_png));
    shadow.texture_png=None;shadow.runtime_textures.remove("_MainTex");shadow
}

/// **Whether the kage becomes a part at all** -- and the answer cannot be "does it have a texture".
///
/// `eyeline_shadow_mesh` clears `texture_png` and the `_MainTex` binding on purpose, to match the
/// original, whose kage material (`cf_m_eyeline_kage`, `toon_eyew_lod0`) has a null `_MainTex`. Unity
/// samples a null texture as **opaque white**, and so do we: the cooked parent gives every texture slot a
/// stand-in from the declaration (`"white"` -> `FColor::White`, alpha 255, built in
/// `PrepareRuntimeSharedMaterial.cpp:184-192`), the runtime only checks that default exists
/// (`KKRuntimeSharedMaterial.cpp:491`) and binds just the slots the part supplies (`:494`). So an absent
/// `_MainTex` is a *correct* reproduction, not an empty part -- which is why gating emission on
/// `texture_png.is_some()` deleted the kage outright on every card and we drew no eye shadow at all, while
/// `OK_HEAD_DETAIL_TAKEN_OFF=1` (which forces the texture to opaque white, so the field becomes `Some`)
/// made the ring appear. B line measured the hole: hiding our kage moved 5 px, against the reference's
/// 4,767 px ring (2026-12-11).
///
/// What the part needs to exist is its **material**: the kage's identity is renderer slot 1, and the
/// material is also what resolves its shader family. Taking the stroke's family instead once dropped the
/// whole part (`extract.rs`'s note on kks_Saria: the stroke had the KKUSS shader while the shadow stayed
/// `Koikano/main_eyew`), so the caller keeps using the kage's own blend.
///
/// **Prediction when this opens** (so the shoot can falsify it): the part is produced and the ring appears,
/// but in **white**, not the reference's lilac -- that lilac is the shader's own `_shadowcolor` default
/// (`ForgeEyeWhiteLodBindings.inl:19`), and `KKRuntimeSharedMaterial.cpp:415` washes it to white whenever
/// shadows are off, because `FString::operator==` ignores case and the rule is written for `_ShadowColor`.
/// So the acceptance for this change is "the ring is there", never "the ring is lilac".
pub(crate) fn kage_is_a_part(kage:&ExtractedMesh)->bool { kage.mat.is_some() }

/// The face's `_NormalMapDetail` as its shader samples it, and what is said of the sampling: a KKUTS or KKUSS skin through an
/// sRGB slot, as the body's (`body_detail_normal_for_srgb_slot`), every other one as numbers.
pub(crate) fn face_detail_normal(mat: Option<&crate::unity::MeshMaterial>, values: Vec<u8>) -> (Vec<u8>, Option<[i32; 5]>) {
    if !mat.is_some_and(|m| crate::is_kkuss_shader(&m.shader) || crate::is_kkuts_shader(&m.shader)) { return (values, None); }
    let wrap = mat.and_then(|m| m.tex_wraps.get("_NormalMapDetail").copied()).unwrap_or(0);
    (crate::clothes_texture::body_detail_normal_for_srgb_slot(values), Some([1, wrap, wrap, 1, 1]))
}

/// **The body's render material carries no line pass**, because in the original it does not either.
///
/// KK hands both halves of that pass to the *composite*: `_LineMask` and `_linetexon` go to `matDraw`, the
/// material `CustomTextureControl` bakes the body texture with (`ChaControl.cs:4877`/`:4893`). Its renderer's
/// material gets neither, which is why the reference draws no collarbone V, no finger strokes and no navel dot
/// there, and why setting the original's `_linetexon` to 0 moves zero pixels: the flag is at its declared 1 on
/// that side too, and the *mask* is what is absent. An absent mask samples **black** -- the shader asset itself
/// declares `_LineMask`'s default as `black` (read from the installed KKUTS zipmod's property table) -- so the
/// pass multiplies by nothing.
///
/// We deliver the draw material as the renderer's, so both halves landed on the render pass and we drew strokes
/// the original does not: 136 px on c01's torso and 1,157 px on c12's, whose body includes the hands (B line,
/// 2026-12-11). **Not writing the flag is not enough and was the first attempt's mistake**: `_linetexon`'s
/// declared default is 1 (the same property table), so an absent key leaves the pass on -- the card reader
/// measured every body MID at 1 while the extract wrote 0 somewhere upstream. What turns it off the way the
/// original has it off is leaving the mask unbound, and that is what this does: `KKRuntimeMaterial.cpp` only
/// adds `_LineMask` when the view carries bytes for it.
///
/// Scope is the body, and the flag is left alone: the face is the one non-body part that both carries
/// `_linetexon` and draws with it (24 px on c12's head), so a change made for the KKUTS *family* would delete
/// those. Keeping `line_mask_png` out of the delivered material does not throw the mask away as source data --
/// it is still what a future body composite would bake, which is where it belongs.
pub(crate) fn strip_body_render_line_inputs(mesh:&mut ExtractedMesh) {
    mesh.line_mask_png=None;
    mesh.runtime_textures.remove("_LineMask");
    if let Some(mat)=mesh.mat.as_mut() {
        // The flag is not ours to write on this material: on that side it is simply not set, and its declared
        // default is what applies. Writing 0 reaches the same picture by a state the original never has, and it
        // hides why the mask was bound in the first place.
        mat.floats.remove("_linetexon");
    }
}

pub(crate) fn head_detail_source_spec(card:&CardInfo,ln:&str)->Option<(i32,i32,Vec<&'static str>,[f32;4])> {
    Some(if ln.contains("mayuge") {
        (406,card.eyebrow_id,vec!["EyebrowTex"],card.eyebrow_color)
    } else if ln.contains("eyeline") && ln.contains("low") {
        (413,card.eyeline_down_id,vec!["EyelineDownTex"],card.eyeline_color)
    } else if ln.contains("eyeline") && ln.ends_with("_kage") {
        (412,card.eyeline_up_id,vec!["EyelineShadowTex"],card.skin_color)
    } else if ln.contains("eyeline") {
        (412,card.eyeline_up_id,vec!["EyelineUpTex"],card.eyeline_color)
    } else if ln.contains("nose") {
        (414,card.nose_id,vec!["NoseTex"],[1.;4])
    } else if ln.contains("hitomi") && ln.contains("02") {
        let c=mix4(card.eye_color,card.eye_sub_color,0.65);
        (408,card.pupil_ids[usize::from(ln.contains("_r"))],vec!["EyeTex"],lin_to_srgb(c))
    } else if ln.contains("hitomi") {
        (407,card.white_id,vec!["EyeWhiteTex"],card.white_base_color)
    } else {return None;})
}

pub(crate) fn head_detail_original_wrap(game:&Path,vanilla:&ChaListCatalog,mods:&ChaListCatalog,
    card:&CardInfo,guid_index:&std::collections::HashMap<String,PathBuf>,ln:&str)->Option<i32> {
    let (cat,id,keys,_)=head_detail_source_spec(card,ln)?;
    if cat==407 || cat==408 {return Some(1);} // CreateEyeTexture installed its RT.
    let entry=face_detail_entry_for_property(vanilla,mods,card,guid_index,cat,id,None)?;
    let mut names=vec![];
    for key in keys {
        let base=entry.info(key);
        if !base.is_empty() && base!="0" {names.extend(detail_asset_names(&base,ln.contains("eyeline"),card.head_id));}
    }
    if !entry.main_tex.is_empty() && entry.main_tex!="0" {names.extend(detail_asset_names(&entry.main_tex,ln.contains("eyeline"),card.head_id));}
    if names.is_empty() || entry.main_ab.is_empty() || entry.main_ab=="0" {return Some(0);} // ChangeTexture(null).
    let refs:Vec<&str>=names.iter().map(String::as_str).collect();
    named_texture_sampling(game,&entry,&entry.main_ab,&refs).map(|s|s.wrap_u)
}

#[cfg(test)]
#[test]
#[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
pub(crate) fn runtime_texture_catalog_wrap_matches_native() {
    let game=&crate::test_support::game_path("");
    let card=crate::card::parse_card(&game.join("UserData/chara/female/KK_346095.png")).unwrap();
    let vanilla=load_characustom_dir(&game.join("abdata/list/characustom"));
    let mods=crate::list::load_mods_catalog(&game.join("mods"));
    let wanted=card.resolves.iter().map(|r|r.mod_id.clone()).collect();
    let guids=crate::mods::find_guids(&game.join("mods"),Some(&wanted));
    // Independent native R6 rows: catalog眉毛/眼線 Clamp; create eye RT Clamp.
    for name in ["cf_o_mayuge","cf_o_eyeline","cf_ohitomi_l02"] {
        assert_eq!(head_detail_original_wrap(game,&vanilla,&mods,&card,&guids,name),Some(1),"{name}");
    }
    // Tongue is not a catalog replacement; MaterialAPI keeps its asset's wrap.
    assert_eq!(head_detail_original_wrap(game,&vanilla,&mods,&card,&guids,"o_tang"),None);
}

/// **The face's `_DetailMask` is sampled sRGB, because the original's is not the asset -- it is a composited
/// sRGB RenderTexture.**
///
/// `ChaControl.cs:4224` routes the face's detail (`mt_face_detail`) through `customTexCtrlFace.matDraw`, and
/// `CustomTextureCreate.cs:39-40/:186` makes the canvas (`new RenderTexture`, `useMipMap = true`) and blits
/// into it; the B line probed that texture on the original as `type=RenderTexture rt_sRGB=True`, while ours
/// arrived as a plain Texture2D with no sRGB flag. We copy the *source asset's* sampling
/// (`unity.rs:5777-5785`, `texture_sampling_named`), and that asset is linear, so the very same program line
/// -- `KKUTSProgram.inl:322-323`, `albedo = saturate(albedo + (_notusetexspecular*R - G) * _DetailMaskScale)`,
/// which is the original's own installed DXBC (its header carries the SHA256) -- reads G as 0.361 where the
/// original reads 0.107. Same formula, same G=92, same scale 0.72, and 250 comes out 217 here against the
/// original's 241 (both points matched to 1 LSB, 2026-12-12).
///
/// **Flagged sRGB whole, R and B included**, because the original's RT is sRGB whole: R feeds the specular
/// term through `t³ * _SpecularColor`, so that moving too is the original's behaviour, not a side effect. A
/// constant cannot stand in for the curve -- scaling `_DetailMaskScale` to 0.2134 matched the forehead and
/// left the ears too bright (183 against 172).
///
/// **Scoped to the face on purpose.** The same scan found four more places where the original composites into
/// an sRGB RT and we hand over the asset's flag: the **body's** detail (`ChaControl.cs:4893`, `mt_body_detail`
/// -- the cheapest next one, and it has reference shots already), the face's main texture (`:3610-3768`), the
/// eye whites and irises (`:3792`, `:3870`) and the clothes (`:2821`, three creates). **None of them follows
/// from this one**: `okchara.rs:969` and `portable_hair.rs:149` deliberately mark `_MainTex` srgb=0 because a
/// native Forge pass runs in gamma space and wants the encoded albedo, so "composited in the original ⇒ sRGB
/// here" would flip those the wrong way. A texture's sRGB is decided by what that shader expects at that slot,
/// not by whether it was composited -- each one needs its own pair of readings first.
pub(crate) fn mark_face_detail_mask_srgb(ln: &str, mesh: &mut ExtractedMesh) {
    mark_face_detail_mask_srgb_map(ln, mesh.detail_mask_png.is_some(), &mut mesh.runtime_textures);
}

/// The same on the map alone, for the site in `unity::attach_material_texs` that writes the entry: there the
/// material is already borrowed out of the mesh, so a whole-mesh `&mut` will not compile.
pub(crate) fn mark_face_detail_mask_srgb_map(
    ln: &str, has_mask: bool, runtime_textures: &mut std::collections::BTreeMap<String, [i32; 5]>,
) {
    // **What this substring gate actually selects, measured rather than assumed.**
    //
    // `ln` is the mesh name and the material name lowercased and joined, so `contains("face")` declares a
    // set nobody listed. Measured across the twelve reference cards plus a heavily modded local one
    // (13 cards, `OK_CARD_TEX_SIZES=1`, every `RTSITE … property=_DetailMask` row collected): the only
    // part whose joined name contains `face` **and** carries a detail mask is `cf_O_face cf_m_face_00`.
    // The difference set is empty, so today the gate is the face.
    //
    // The near miss worth naming: a card's MaterialEditor records do carry names like `cf_m_face_眼影` and
    // `cf_m_face_eyewshite_眼白4`, which would match -- but those are the **card's** records, typed by the
    // maker in MaterialEditor, not the material names on the meshes we open, and this gate only ever sees
    // the latter. So the eye-shadow and eye-white parts are not reachable through here (2026-12-12, after
    // the pain-points line flagged the gate's scope as undeclared).
    if !ln.contains("face") || !has_mask { return }
    match runtime_textures.get_mut("_DetailMask") {
        // Only the sRGB bit is this cut's claim; filter, wrap and mip stay whatever the source said.
        Some(settings) => settings[3] = 1,
        // No entry at all means the UE side falls back to its own defaults, and those are what made the
        // texture arrive unflagged. The other four fields here are the neutral ones (bilinear, clamp, no
        // mip policy): this cut asserts the sRGB bit, and says so rather than implying the rest was measured.
        None => { runtime_textures.insert("_DetailMask".into(), [1, 0, 0, 1, 0]); }
    }
}

/// The list row stores texture *keys* (EyebrowTex...) whose values are the asset names inside main_ab. Eyeline
/// (`head_suffix`) also tries `_{headId}` (ChaControl.cs:4043).
pub(crate) fn detail_names(entry: &ListEntry, keys: &[&str], head_suffix: bool, head_id: i32) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for base in keys.iter().map(|k| entry.info(k)).filter(|s| !s.is_empty() && s != "0") {
        names.extend(detail_asset_names(&base, head_suffix, head_id));
    }
    if !entry.main_tex.is_empty() && entry.main_tex != "0" {
        names.extend(detail_asset_names(&entry.main_tex, head_suffix, head_id));
    }
    names
}

/// The iris's picture with KSOX's overlay for under the drawing laid on it, and whether it is linear then.
pub(crate) fn iris_over_its_underlay(png: Vec<u8>, linear: bool, under: Option<&[u8]>, limit: u32) -> (Vec<u8>, bool) {
    let Some(overlay) = under else { return (png, linear) };
    let encoded = if linear { linear_texture_to_srgb_png(&png).unwrap_or(png) } else { png };
    (crate::clothes_texture::composite_overlay_space_at(&encoded, overlay, true, true, limit).unwrap_or(encoded), false)
}

pub(crate) fn resolve_head_detail_texture(
    game_root: &Path,
    vanilla: &ChaListCatalog,
    mod_catalog: &ChaListCatalog,
    card: &CardInfo,
    guid_index: &std::collections::HashMap<String, PathBuf>,
    outfit: i32,
    mesh: &mut ExtractedMesh,
    head_texs: &[(String, Vec<u8>)],
    body_texs: &[(String, Vec<u8>)],
) {
    // **Unconditional, for the eye lines only: did this function run at all, and on what.**
    //
    // 2026-12-12: the eye-line colour write landed and was measured working in the CLI
    // (`prefab_was=Some([1,1,1,1])` -> the card's own colour), and in the reader the material stayed 1,1,1,1
    // with **neither** the new report nor the older `_kage` one in the log -- while another line printed
    // through the same channel in the same open. `profile::line` writes `eprintln!` *and* `ffi_log`, so the
    // pipe is not the suspect: either this function did not run for those parts, or it returned before the
    // write. One stamp at the entry tells those apart, and it has to be unconditional, because the whole
    // point is that the switch-gated reports did not appear. Four lines per open, named parts only.
    {
        let ln = mesh.name.to_ascii_lowercase();
        if ln.contains("eyeline") || ln.contains("mayuge") {
            crate::profile::line(format!(
                "ok-extract: HDET-ENTRY part={} prefab_shader={:?} has_tex={} has_spec={}",
                mesh.name,
                mesh.mat.as_ref().map(|m| m.shader.clone()),
                mesh.texture_png.is_some(),
                head_detail_source_spec(card, &ln).is_some()));
        }
    }
    // Native stderr can synchronously stall a redirected pipe/file. Runtime
    // selection timings are returned as structured data; per-asset text is
    // opt-in diagnostics and must not block ordinary editing.
    let diagnostics=std::env::var_os("OK_DIAG").is_some()||std::env::var_os("OK_APPEARANCE_PROFILE").is_some();
    let ln = mesh.name.to_ascii_lowercase();
    // Draw materials are not create_* RenderTextures. Replay MaterialEditor
    // before deciding the shader, retaining the source material and textures.
    apply_me_shader(game_root, Some(&card.me_shader), 0, "head", None, mesh);
    apply_me_floats(&card.me_float, 0, "head", None, mesh);
    apply_head_draw_material_overrides(card, mesh);
    let detail_spec = head_detail_source_spec(card, &ln);
    let is_kkuts = mesh.mat.as_ref().is_some_and(|m| crate::is_kkuts_shader(&m.shader) || crate::is_kkuss_shader(&m.shader));
    if is_kkuts && detail_spec.is_some() {
        let cat = detail_spec.as_ref().map_or(0, |s| s.0);
        let cpu_tints_color = matches!(cat, 406 | 412 | 413);
        if let Some(name) = mesh.mat.as_ref().map(|m| crate::card::me_mat_key(&m.name)) {
            for ((object, coord, slot, material, prop), value) in &card.me_color {
                if *object == 4 && *coord == 0 && *slot == 0 && *material == name {
                    let key = if prop.starts_with('_') { prop.clone() } else { format!("_{prop}") };
                    if cpu_tints_color && key.eq_ignore_ascii_case("_Color") { continue; }
                    set_material_color(mesh, &key, *value);
                }
            }
            if cpu_tints_color { set_material_color(mesh, "_Color", [1.0; 4]); }
        }
        let convert_normals = material_editor_converts_normals(game_root);
        if let Some(png) = me_texture(Some(&card.me_tex), 0, "head", None, mesh, "normalmap").map(|p| p.to_vec()) {
            mesh.normal_map_png = Some(png);
            mark_material_editor_texture(mesh, "_NormalMap");
        }
        if convert_normals {
            if let Some(png) = mesh.normal_map_png.take() {
                let overridden = me_texture(Some(&card.me_tex), 0, "head", None, mesh, "normalmap").is_some();
                let srgb = overridden || mesh.runtime_textures.get("_OKSourceNormalMap").is_some_and(|s| s[3] == 1);
                mark_native_runtime_normal_texture(mesh, "_NormalMap");
                mesh.normal_map_png = Some(normal_map_stored_png_from(png, srgb, !overridden, overridden, "_NormalMap"));
            }
        }
        for (prop, target) in [("detailmask", "_DetailMask"), ("linemask", "_LineMask"), ("alphamask", "_AlphaMask"), ("colormask", "_ColorMask")] {
            if let Some(png) = me_texture(Some(&card.me_tex), 0, "head", None, mesh, prop).map(|p| p.to_vec()) {
                mark_material_editor_texture(mesh, target);
                match prop {
                    "detailmask" => mesh.detail_mask_png = Some(png),
                    "linemask" => mesh.line_mask_png = Some(png),
                    "alphamask" => mesh.alpha_mask_png = Some(png),
                    _ => mesh.color_mask_png = Some(png),
                }
            }
        }
        mark_face_detail_mask_srgb(&ln, mesh);
    let non_iris_extra: &[&str] = if !ln.contains("hitomi") { &["_overtex1", "_overtex2", "_overtex3", "_expression"] } else { &[] };
        for &slot in crate::KKUTS_EXTRA_TEXTURE_SLOTS.iter().chain(non_iris_extra.iter()) {
            let key = slot.trim_start_matches('_').to_ascii_lowercase();
            let replacement = me_texture(Some(&card.me_tex), 0, "head", None, mesh, &key).map(|p| p.to_vec());
            let replaced = replacement.is_some();
            if let Some(png) = replacement.or_else(|| mesh.shader_extra_textures.remove(slot)) {
                if replaced { mark_material_editor_texture(mesh, slot); }
                let png = if matches!(slot, "_NormalMapForMatCap" | "_NormalMapa") && convert_normals {
                    let srgb = replaced || mesh.runtime_textures.get(&format!("_OKSource{}", slot.trim_start_matches('_'))).is_some_and(|s| s[3] == 1);
                    mark_native_runtime_normal_texture(mesh, slot);
                    normal_map_stored_png_from(png, srgb, !replaced, replaced, slot)
                } else if !replaced { flip_png_v(&png).unwrap_or(png) } else { png };
                mesh.shader_extra_textures.insert(slot.into(), png);
            }
        }
    }
    if (is_kkuts && detail_spec.is_none()) || mesh.mat.as_ref().is_some_and(|m|m.shader.eq_ignore_ascii_case("xukmi/MainItemPlus")) {
        // Head draw materials can also be replaced by the installed native
        // item program. Keep its raw albedo and use the same runtime normal
        // encoding/row boundary as native accessories, without CPU tinting.
        let convert_normals=material_editor_converts_normals(game_root);
        if convert_normals {
            if let Some(png)=mesh.normal_map_png.take() {
                mark_native_runtime_normal_texture(mesh,"_NormalMap");
                mesh.normal_map_png=Some(normal_map_stored_png(png,false,true));
            }
        }
        if me_maintex(Some(&card.me_tex),0,"head",None,mesh).is_none() {
            mesh.texture_png=mesh.texture_png.take().map(|png|flip_png_v(&png).unwrap_or(png));
        }
        if mesh.texture_png.is_none() {mesh.texture_png=crate::unity::solid_png([1.;4],8,8);}
        for name in ["_NormalMapDetail","_AnotherRamp","_EmissionMask","_ReflectionMapCap","_ReflectMapDetail","_Texture2","_Texture3","_liquidmask"].into_iter().chain(if is_kkuts { crate::KKUTS_EXTRA_TEXTURE_SLOTS } else { &[] }.iter().copied()).chain(if is_kkuts { ["_overtex1","_overtex2","_overtex3","_expression"].as_slice() } else { &[] }.iter().copied()) {
            let key=name.trim_start_matches('_').to_ascii_lowercase();
            let replacement=me_texture(Some(&card.me_tex),0,"head",None,mesh,&key).map(|png|png.to_vec());
            let replaced=replacement.is_some();
            if let Some(png)=replacement.or_else(||mesh.shader_extra_textures.remove(name)) {
                if replaced {mark_material_editor_texture(mesh,name);}
                let png=if matches!(name,"_NormalMapDetail"|"_NormalMapForMatCap"|"_NormalMapa")&&convert_normals {
                    mark_native_runtime_normal_texture(mesh,name);
                    normal_map_stored_png(png,false,true)
                } else if !replaced {flip_png_v(&png).unwrap_or(png)} else {png};
                mesh.shader_extra_textures.insert(name.into(),png);
            }
        }
        return;
    }
    if mesh.mat.as_ref().is_some_and(|m| matches!(
        m.shader.to_ascii_lowercase().as_str(),
        "koikano/main_clothes_item_glasses" | "shader forge/toon_glasses_lod0"
    )) {
        if let Some(name) = mesh.mat.as_ref().map(|m| crate::card::me_mat_key(&m.name)) {
            for ((object, coord, slot, material, prop), value) in &card.me_color {
                if *object == 4 && *coord == 0 && *slot == 0 && *material == name {
                    let key = if prop.starts_with('_') { prop.clone() } else { format!("_{prop}") };
                    set_material_color(mesh, &key, *value);
                }
            }
        }
        let c4 = crate::accessories::mat_color(mesh, "_Color4");
        set_material_color(mesh, "_Color4", c4);
        let me_main = me_maintex(Some(&card.me_tex), 0, "head", None, mesh).map(|p| p.to_vec());
        let main_from_me = me_main.is_some();
        if let Some(png) = me_main {
            mesh.texture_png = Some(png);
            mark_material_editor_main_texture(mesh);
        }
        let null_main = mesh.mat.as_ref().is_some_and(|mat| mat.slot("_MainTex").is_none_or(str::is_empty));
        let native_main = if null_main && !main_from_me {
            crate::unity::solid_png([1.; 4], 1, 1)
        } else if main_from_me {
            mesh.texture_png.clone().or_else(|| crate::unity::solid_png([1.; 4], 1, 1))
        } else {
            mesh.texture_png.as_deref().and_then(flip_png_v).or_else(|| mesh.texture_png.clone()).or_else(|| crate::unity::solid_png([1.; 4], 1, 1))
        };
        if let Some(png) = native_main {
            mesh.shader_extra_textures.insert("_MainTex".into(), png);
        }
        let base = mesh.shader_extra_textures.get("_MainTex").map(Vec::as_slice);
        mesh.texture_png = crate::accessories::bake_accessory_glass_color(base, c4);
        let override_ramp = me_texture(Some(&card.me_tex), 0, "head", None, mesh, "glassramp").map(|p| p.to_vec());
        let ramp_from_me = override_ramp.is_some();
        if let Some(data) = override_ramp.or_else(|| mesh.shader_extra_textures.remove("_GlassRamp")) {
            if ramp_from_me { mark_material_editor_texture(mesh, "_GlassRamp"); }
            let data = if ramp_from_me { data } else { flip_png_v(&data).unwrap_or(data) };
            mesh.shader_extra_textures.insert("_GlassRamp".into(), data);
        }
        let me_norm = me_texture(Some(&card.me_tex), 0, "head", None, mesh, "normalmap").map(|p| p.to_vec());
        let norm_overridden = me_norm.is_some();
        if let Some(png) = me_norm {
            mesh.normal_map_png = Some(png);
            mark_material_editor_texture(mesh, "_NormalMap");
        }
        if material_editor_converts_normals(game_root) {
            if let Some(png) = mesh.normal_map_png.take() {
                let srgb = norm_overridden || mesh.runtime_textures.get("_OKSourceNormalMap").is_some_and(|s| s[3] == 1);
                mark_native_runtime_normal_texture(mesh, "_NormalMap");
                mesh.normal_map_png = Some(normal_map_stored_png_from(png, srgb, !norm_overridden, norm_overridden, "_NormalMap"));
            }
        }
        if let Some(png) = mesh.normal_map_png.as_ref() {
            mesh.shader_extra_textures.insert("_NormalMap".into(), png.clone());
        }
        return;
    }
    if head_uses_item_draw(mesh) {
        // MaterialEditor also converts head normals to a runtime RT. Share
        // the same verified blit path as body/clothes/accessories.
        if material_editor_converts_normals(game_root) {
            mesh.normal_map_png = mesh.normal_map_png.take().map(convert_runtime_normal_map);
        }
        // The shader defaults to white MainTex. UE evaluates all four draw
        // colours; a null tongue texture must not become a guessed pink.
        if mesh.texture_png.is_none() {
            mesh.texture_png = crate::unity::solid_png([1.0; 4], 8, 8);
        }
        return;
    }
    // Material Editor replaces _MainTex, not the draw material's _Color.
    // ChaControl.ChangeSettingEyebrowColor / ChangeSettingEyelineColor set
    // _Color separately, and ME can override that property again. The dump
    // RenderTexture therefore matches this PNG before the display tint.
    if let Some(png) = me_maintex(Some(&card.me_tex), 0, "head", None, mesh) {
        let base_color = if ln.contains("mayuge") {
            Some(card.eyebrow_color)
        } else if ln.contains("eyeline") && ln.ends_with("_kage") {
            Some(card.skin_color)
        } else if ln.contains("eyeline") {
            Some(card.eyeline_color)
        } else {
            None
        };
        let draw_color = me_material_color(
            Some(&card.me_color), 0, "head", None, mesh, "color"
        ).or(base_color);
        if diagnostics { crate::appearance::timings::measure("detail.log",||eprintln!(
            "ok-extract: ME MainTex role=head name={} mat={} bytes={} draw_color={draw_color:?}",
            mesh.name,
            mesh.mat.as_ref().map(|m| m.name.as_str()).unwrap_or(""),
            png.len()
        )); }
        // **The three values the `tint_png` family's readings cannot be told apart without.** The B line
        // measured our c01 eyeline texture as a flat 0 where the reference's is 65..216, and on c12 the
        // same path gives 25..74 -- so the question is whether the multiplier is near-zero (the card's
        // own colour) or the multiply loses it. `tint_png` multiplies in byte space with a clamp
        // (`unity/tints.rs:461-469`), so a 0 out of a non-zero in would be a defect; a 0 out of a 0 in
        // is the card. Printed for every part on this path, with the material name, because the eyeline
        // is two materials in the original (`:591`: slot 0 stroke * eyelineColor, slot 1 kage *
        // skinMainColor) and a reading that does not say which one is not comparable (2026-12-12).
        let tinted = draw_color.and_then(|color| crate::unity::tint_png(png, color));
        if let Some(color) = draw_color {
            let rng = |p: &[u8]| crate::teximg::load_from_memory(p).ok().map(|i| {
                let rgba = i.into_rgba8();
                let (mut lo, mut hi) = (255u8, 0u8);
                for px in rgba.pixels() { if px[3] >= 128 { for c in 0..3 { lo = lo.min(px[c]); hi = hi.max(px[c]); } } }
                (lo, hi)
            });
            crate::profile::line(format!(
                "ok-extract: EYELINETINT site=head_body.rs:576-me-maintex part={} material={} \
                 tint_in={color:?} in_rgb={:?} out_rgb={:?} delivered_color={:?} \
                 (ranges are min..max over pixels with alpha >= 128; tint_png multiplies in byte space)",
                mesh.name, mesh.mat.as_ref().map_or("-", |m| m.name.as_str()),
                rng(png), tinted.as_deref().and_then(rng),
                mesh.mat.as_ref().and_then(|m| m.color("_Color"))));
        }
        let drawn = tinted.unwrap_or_else(|| png.to_vec());
        // Material Editor's own `_Color` stands over the card's: nothing a slider moves is in this texture then.
        let mine = base_color.is_some() && me_material_color(Some(&card.me_color), 0, "head", None, mesh, "color").is_none();
        crate::live_face::leave_thin(&drawn, png, &mesh.name, mine, false, true, draw_color.filter(|_| !mine));
        mesh.texture_png = Some(drawn);
        // CreateEyeTexture/CreateEyeWhiteTexture have installed their RT on
        // these same targets before ME runs, even when the CPU bake is skipped.
        if ln.contains("hitomi") { mark_runtime_main_texture(mesh); }
        if let Some(wrap)=head_detail_original_wrap(game_root,vanilla,mod_catalog,card,guid_index,&ln) {
            // ChaControl's catalog ChangeTexture precedes MaterialEditor;
            // the prefab's texture is no longer the replaced source.
            // This entry is a *wrap carrier*: `:389` below overwrites it unconditionally before the
            // `return`, so its `mip_policy` 0 never reaches the ABI (measured 2026-12-08: of 2149 parts
            // shipping a `_MainTex` record, 0 carry `mip_policy=0`). It goes through `set_runtime_texture`
            // anyway, because the day someone moves that overwrite or adds an early return above it, the 0
            // starts shipping -- and a write that bypasses the instrument is diagnosed with no instrument.
            crate::clothes_texture::set_runtime_texture(
                &mut mesh.runtime_textures,"_MainTex",[1,wrap,wrap,1,0]);
        }
        mark_material_editor_main_texture(mesh);
        return;
    }
    // ChaListDefine.CategoryNo values from ChaListDefine.cs.
    let Some((cat,id,keys,tint))=head_detail_source_spec(card,&ln) else {return;};
    // **Which card colour each head detail is tinted with, at the point it is chosen.** The iris
    // (`cat` 408) takes `mix4(card.eye_color, card.eye_sub_color, 0.65)` -- and `card.eye_color` is the
    // field `card.rs:1919`'s `> 0.05` floor can skip, in which case the mix runs on the **default**
    // (a blue) instead of the card's near-black. So that floor's blast radius is the whole iris tint,
    // not one pupil field, and this line is what says so per card (2026-12-12).
    crate::profile::line(format!(
        "ok-extract: HEADDETAIL part={ln} cat={cat} id={id} keys={keys:?} tint={tint:?}"));
    // **Which colour we actually give which slot**, unconditional. `rendEyelineUp` carries two materials on one
    // id: slot 0 is `EyelineUpTex * eyelineColor` (the stroke) and slot 1 is `EyelineShadowTex * skinMainColor`
    // (the kage; `ChaControl.cs:4046/4073`, `Docs/ERROR_LOG.md` E-196). A reading of the *picture* cannot tell
    // "we drew the wrong slot" from "we drew the right slot in the wrong colour", and those two have different
    // fixes -- so the pairing is printed from this side: the key names the slot, `tint=` is the colour this part
    // actually gets, and the card's own two colours stand beside it so both ends are comparable without a shoot.
    // `me_color=` is the mirror on our side of "did the card's MaterialEditor override this material's
    // `_Color`": `None` means the card carries no override for it, so a difference in the picture cannot be
    // blamed on one. Read through `material_editor::me_material_color`, the same lookup the face's overcolours
    // use, so this is not a second spelling of the key.
    let me_color = crate::material_editor::me_material_color(Some(&card.me_color), 0, "head", None, mesh, "color");
    // `prefab_color=` is the material's **authored** `_Color`, as the bundle ships it. It is the value the game
    // keeps when nothing overwrites it -- and for the eyeline shadow something can fail to:
    // `UpdateEyelineShadowColor` (KK `ChaControl.cs:4140`, KKS `:4065-4073`) returns early when
    // `2 > rendEyelineUp.materials.Length`, so on a renderer with one material slot1's `_Color` is never
    // written. It varies per head bundle, which no card field does, so it is the only candidate left that can
    // differ card by card; printed here so "the card has no such colour" and "the colour is not from the card"
    // stop looking alike.
    let prefab_color = mesh.mat.as_ref().and_then(|m| m.color("_Color"));
    // **The kage's `_Color` is the card's `skinMainColor`, and the game writes it at runtime.**
    // `UpdateEyelineShadowColor` (KK `ChaControl.cs:4140`, KKS `:4065-4073`) sets `materials[1]._Color` to
    // `skinMainColor` whenever the renderer has a slot 1 -- and it does here (`slot1_from=renderer`). We were
    // delivering the prefab's authored `_Color` instead, which B line pinned as an identity on c04: delivered
    // (0.871367, 0.700373, 0.656731) is sRGB->linear of the prefab's (0.9411765, 0.8545074, 0.8304498) to the
    // fifth decimal in all three channels, while the value the original carries is `skinMainColor`
    // (0.95089287, 0.9213291, 0.887217). So the ring came out warmer and darker than the reference, in the
    // direction measured: ours (205,187,211) against (198,195,215), too much red and too little blue.
    //
    // **Written into `_Color`, not baked into a texture**, which is what the drawn-line arm below does for the
    // stroke and the eyebrow: the kage's `_MainTex` has to stay absent, because absent is what Unity and our
    // cooked parent both sample as opaque white, and that is what makes the part draw at all (`kage_is_a_part`).
    // Baking a solid PNG here would also take alpha from the colour field, while the program reads
    // `o0.w = _MainTex.a` (`ForgeEyeWhiteLodProgram.inl:32`). This is also why the exclusion recorded below
    // ("kage needs the recipe branch and the ambient alpha together") does not apply to this write: it is the
    // colour, not the texture, and it touches neither.
    //
    // The card's own MaterialEditor override wins over it, as it does for the stroke: on that side ME is applied
    // to the renderer's material after the game's write.
    if ln.ends_with("_kage") {
        let color = me_color.unwrap_or(tint);
        if let Some(mat) = mesh.mat.as_mut() {
            // Alpha stays 1: the program takes opacity from `_MainTex.a`, and every card's `skinMainColor.a`
            // in hand is 1.0 -- writing the field's alpha would be a second, unmeasured change.
            mat.colors.insert("_Color".to_string(), [color[0], color[1], color[2], 1.0]);
        }
        crate::profile::line(format!(
            "ok-extract: eyeline shadow color written=_Color tint={tint:?} me_color={me_color:?} \
             prefab_was={prefab_color:?} (ChaControl UpdateEyelineShadowColor)"));
    } else if ln.contains("eyeline") {
        // **And the eye lines themselves, which until now kept the prefab's white.**
        //
        // `head_detail_source_spec` already picks `eyelineColor` for the upper and lower line (`:222/:226`),
        // and our own log printed it -- but only the `_kage` branch above ever wrote a colour, so the
        // material kept the prefab's 1 and the lines came out as light as the texture. Measured by the B
        // line on 2026-12-12: dark part 43,39,37 against the original's 29,27,25; `_Color`=0 drove it to
        // 19,15,15 (so the material does consume it), and the card's own 0.35 landed on 33,29,28 -- the gap
        // from +14 to +4. The value goes in **raw**: 0.35 as authored is what matched, so this is not the
        // place for a colour-space conversion (and `KKRuntimeSharedMaterial.cpp:112` already decides that
        // question one layer down, for every colour alike).
        let color = me_color.unwrap_or(tint);
        if let Some(mat) = mesh.mat.as_mut() {
            // Alpha stays 1 for the same reason as the shadow above: opacity comes from `_MainTex.a`.
            mat.colors.insert("_Color".to_string(), [color[0], color[1], color[2], 1.0]);
        }
        crate::profile::line(format!(
            "ok-extract: eyeline color written=_Color part={ln} tint={tint:?} me_color={me_color:?} \
             prefab_was={prefab_color:?} (the card's eyelineColor, raw)"));
    }
    // **Every card colour whose blue beats its red**, unconditional. The eyeline shadow the original draws on
    // some cards is measurably blue-dominant while every colour we feed it (`skinMainColor`, the prefab's
    // authored `_Color`, `eyeshadowColor`) is red-dominant, so "no card field can produce it" is a claim about
    // the whole card, not about the three fields we happened to print. Listing the field names that even have
    // the right hue keeps "the card has no such colour" apart from "we only looked at three colours".
    let blue_fields: Vec<String> = [
        ("hairColor",card.hair_color),("skinMainColor",card.skin_color),("clothesColor",card.clothes_color),
        ("eyeColor",card.eye_color),("eyeSubColor",card.eye_sub_color),("eyebrowColor",card.eyebrow_color),
        ("eyelineColor",card.eyeline_color),("nipColor",card.nip_color),("underhairColor",card.underhair_color),
        ("skinSubColor",card.skin_sub_color),("nailColor",card.nail_color),("moleColor",card.mole_color),
        ("hlUpColor",card.hl_up_color),("hlDownColor",card.hl_down_color),
        ("whiteBaseColor",card.white_base_color),("whiteSubColor",card.white_sub_color),
        ("lipLineColor",card.lip_line_color),("eyeHiColor",card.eye_hi_color),("cheekColor",card.cheek_color),
        ("eyeshadowColor",card.eyeshadow_color),("lipColor",card.lip_color),
        ("paintColor0",card.paint_colors[0]),("paintColor1",card.paint_colors[1]),
    ].into_iter().filter(|(_,c)| c[2] > c[0])
        .map(|(n,c)| format!("{n}=({},{},{})", (c[0]*255.) as i32, (c[1]*255.) as i32, (c[2]*255.) as i32))
        .collect();
    crate::profile::line(format!("ok-extract: card blue-dominant colours n={} {}",
        blue_fields.len(), blue_fields.join(" ")));
    crate::profile::line(format!("ok-extract: head detail slot part={ln} cat={cat} id={id} keys={keys:?} \
        material={} tint={tint:?} me_color={me_color:?} prefab_color={prefab_color:?} head_id={} \
        card.eyelineColor={:?} card.skinMainColor={:?} card.eyeshadowColor={:?}",
        mesh.mat.as_ref().map_or("-", |m| m.name.as_str()), card.head_id, card.eyeline_color, card.skin_color,
        card.eyeshadow_color));
    let pupil_property=if ln.contains("_r") {"ChaFileFace.Pupil2"}else{"ChaFileFace.Pupil1"};
    let property = (cat==408).then_some(pupil_property);
    // KSOX's own picture instead of the list's: whatever the list has, nothing (a mod not installed) included.
    if let Some(over)=crate::clothes_texture::ksox_line_kind(&ln).and_then(|kind|ksox_overlay_png(card,outfit,kind)) {
        let listed=(!crate::face_texture::texture_id_taken_off(vanilla, mod_catalog, card, guid_index, cat, id, property))
            .then(||face_detail_entry_for_property(vanilla, mod_catalog, card, guid_index, cat, id, property)).flatten().and_then(|entry|{
                let names=detail_names(&entry,&keys,ln.contains("eyeline"),card.head_id);
                let names:Vec<&str>=names.iter().map(String::as_str).collect();
                (!names.is_empty()).then(||direct_catalog_png(game_root,&entry,&names)).flatten()
            });
        let size=listed.as_deref().and_then(|png|crate::teximg::load_from_memory(png).ok()).map(|i|(i.width(),i.height()));
        let limit=crate::clothes_texture::ksox_size_limit_mult_active();
        let laid=crate::teximg::load_from_memory(&over).ok().and_then(|o|crate::clothes_texture::ksox_line_picture(&o.into_rgba8(),size,limit)).and_then(|i|crate::encode_png(&i));
        if let Some(png)=laid {
            // The colour goes where it goes for the list's texture (below).
            let in_material=ln.contains("eyeline")&&mesh.mat.as_ref().is_some_and(|m|m.shader.eq_ignore_ascii_case("Shader Forge/toon_eyew_lod0"));
            let color=if is_kkuts{me_material_color(Some(&card.me_color),0,"head",None,mesh,"color").unwrap_or(tint)}else{tint};
            let drawn=if in_material{png}else{crate::unity::tint_png(&png,color).unwrap_or(png)};
            let texture=!in_material&&!(is_kkuts&&me_color.is_some());
            crate::live_face::leave_line(&drawn,listed.as_deref(),&mesh.name,texture,ln.contains("eyeline")&&me_color.is_none(),me_color.filter(|_|!texture&&!in_material),
                over,limit,mesh.runtime_textures.get("_MainTex").copied());
            mesh.texture_png=Some(drawn);
            mark_runtime_main_texture(mesh);
            return;
        }
    }
    // **Said, and done for one of the two consumers; the head's own slots are still not acted on.** This
    // branch covers two of them and their state differs, so it is written per consumer: the **body nip**
    // (`body nip id=...: ... we draw none either`) is aligned -- we draw nothing where the original draws
    // nothing -- while the **head detail** slots below still keep the prefab's texture. Saying "not acted on"
    // for the pair made the done half look undone, which costs the next reader a re-evaluation (2026-12-12,
    // Docs/MEASUREMENT_RULES.md: a comment covering several consumers has a per-consumer answer).
    //
    // **Measured 2026-12-12**: 11 of the 12 KK compat cards hit this (3-6 slots each; c08 none), on
    // `eyelineUpId` 412, `eyelineDownId` 413, `nipId` 423, `cf_o_mayuge` 406 and `cf_o_noseline` 414. The
    // trigger is **a mod the card names not being installed here**, so a reference reading is only comparable
    // from a machine missing the same mods: install it and both sides use the mod's texture, with no gap left
    // to see.
    // The id field itself is settled: the original puts 99999999 there and
    // `ChaControl.GetTexture` returns null for it (`face_texture::texture_id_taken_off` quotes the lines), while we
    // keep the prefab's own texture here. What a *null* sampler then draws is a different question -- Unity
    // substitutes its own default for a null texture property, which is not the same as a transparent one -- and
    // making it transparent here changed the part count on 8 of the 12 cards in a way no picture explains yet. So
    // this prints what the original takes off and leaves the drawing alone until B 線 shoots it.
    if crate::face_texture::texture_id_taken_off(vanilla, mod_catalog, card, guid_index, cat, id, property) {
        // The shader name is part of the question, not decoration: what a null `_MainTex` draws is whatever that
        // shader **declares** as the property's default (Unity substitutes it). `--oklib shader-prop _MainTex chara`
        // reads them; over all 608 `chara` bundles `Shader Forge/toon_eyew_lod0` declares `deftex=white` in
        // `bo_head_00`, `bo_head_50` and `chara/54/chara_data_00`, and nothing in that range declares it `black`.
        //
        // Both built-in substitutes are OPAQUE, so neither branch means "nothing is drawn" -- an earlier comment
        // here said `black` would make the eyeline disappear, and the program this family compiles to already
        // refuted that: `ForgeEyeWhiteLodProgram.inl:11-13` clips on `_MainTex.a < 0.5` (the 0.5 is `_Cutoff`'s
        // declared default baked into the blob) and `:32` writes `o0.w = _MainTex.a`. White gives `a=1`, so nothing
        // is clipped and `:29/:31` leave `rgb = 1 * _Color`. The original therefore draws the whole eyeline patch
        // solid in the slot's `_Color`, and B 線's shoot of the original matches that: a solid opaque ring around
        // each eye. What the colour is comes from the card, so `registered id ... colors=` prints it.
        // **And it reaches the list the user sees.** Until 2026-12-11 this branch said it only here, on stderr:
        // the head-detail categories never reach `catalog_textures`'s reporting branch (measured on c12: only
        // cat 401 and 403 have a `catalog resolve` line, while its eyebrow -- gone from the picture -- had **no**
        // row in the 14 gaps at all). So a visible missing part was known to us and never shown, which is the
        // same defect `report_missing_mod_part` was written for. Two rows, mirroring `catalog_textures.rs:941`,
        // because only one reason is true at a time: "the id is a plain vanilla item" holds only when such a row
        // exists. The dedup key is `(kind, cat, id, guid)`, so saying it here as well cannot double-report.
        {
            // The same resolve `texture_id_taken_off` matched, found the same way: a looser match can take a
            // different resolve of this category and name the wrong mod (`face_texture.rs:970-972`).
            let guid = card.resolves.iter()
                .find(|r| r.category_no == cat && property.is_none_or(|p| r.property.eq_ignore_ascii_case(p)))
                .map_or(String::new(), |r| r.mod_id.clone());
            match vanilla.get(cat, id).or_else(|| mod_catalog.get(cat, id)) {
                Some(e) => crate::outfit_gaps::report_missing_mod_part(cat, id, &guid, &e.name),
                None => crate::outfit_gaps::report_missing_mod_texture(cat, id, &guid),
            }
        }
        eprintln!("ok-extract: head detail {ln} cat={cat} id={id} shader={}: the mod is not installed, so the \
            original has 99999999 here and its texture is null; we keep the prefab's own (not yet changed)",
            mesh.mat.as_ref().map_or("-", |m| m.shader.as_str()));
        // `OK_HEAD_DETAIL_TAKEN_OFF=1`: the measuring arm, **default off** (nothing changes without it).
        // It substitutes what the shader *declares*, which for this family is an OPAQUE WHITE texture
        // (`deftex=white`, read above) -- the same thing Unity hands a null property. An earlier arm made it
        // TRANSPARENT instead; that is a third behaviour, neither the original's nor ours, and it is the
        // likely reason the part count moved on 8 of the 12 cards (a fully transparent texel is clipped by
        // `_Cutoff`, so the whole part disappears). That reading is the product of a mis-set experiment, not
        // a mystery; this arm is the one worth shooting. Same shape as the nose's explicit zero selection
        // below, which already substitutes the declared default rather than keeping the prefab's texture.
        //
        // **And the tint has to be multiplied in here.** In this family `_Color` is not left on the draw
        // material **because the colour is already in the texture** -- leaving both multiplies it twice, and
        // the picture comes out `color^2` (0.35 squared is 0.12, not 0.35). That is not hypothetical: a cut
        // of mine wrote `_Color` in the eye-line branch above without returning, so a part reaching this
        // substitution got both, and only the reason spelled out here would have stopped it (2026-12-12).
        // The rule the next reader needs is the *why*, not the prohibition.
        // `:378-380` bakes it into the PNG with `tint_png`, after `:360-371` pick it (the part's own
        // base colour, then the card's ME `_Color` over it). So an arm that writes plain white produces
        // `rgb = 1` -- while the program this comment cites does `rgb = 1 * _Color` (`:434` above). The first
        // version of this arm wrote the untinted white and returned before `:378` ever ran, so every ring came
        // out near-white whatever the card said, and a shoot of it measured the instrument, not the behaviour
        // (2026-12-11; the colour half of that verdict is void, the shape half is not).
        // `tint` is `head_detail_source_spec`'s own choice -- the same selection as `:360-368`, one copy --
        // and `me_color` above is the card's override of it, read through the same lookup as the face.
        // `OK_HEAD_DETAIL_TAKEN_OFF=notint` is the reverse arm: it writes the untinted white again, so the
        // one card whose slot colour is black must come out white. An arm with no reverse arm is not measured.
        let mode = std::env::var("OK_HEAD_DETAIL_TAKEN_OFF").unwrap_or_default();
        // **The two families this is now the default for: the stroke and the eyebrow.** `2307637d9` substituted
        // the declaration for them from `extract.rs`, *after* this function has returned -- so the shape came out
        // right and the colour did not: the shoot measured c09's ring at (255,255,255) against a (0,0,0)
        // reference, and c12's eyebrow white against (169,156,168) (B's 264-168). The colour is baked into the
        // PNG in this family (`:599` `tint_png`), and that bake only runs on the path that *found* a texture, so
        // a substitute written anywhere later is white by construction. Writing it here is what gives it the
        // slot's colour. **kage and the nose stay out**: kage needs the recipe branch and the ambient alpha
        // together (readings 四十九/五十三), and the nose is already correct as "draw nothing" -- a coloured
        // opaque quad there would bring back the band the shoot just measured at 0 and +0.9.
        let drawn_line = (ln.contains("eyeline") && !ln.ends_with("_kage")) || ln.contains("mayuge");
        if mode == "1" || mode == "notint" || drawn_line {
            // So the shoot's "which arms this run actually ran on" can see it: that report greps the reader's log
            // for `OK arm NAME=VALUE` (`Tools/kk_reader_shots.lua:682`), and this env-var arm printed nothing at
            // all -- the line said `<none>` while the arm was on, which is a false guarantee that looks true.
            if !mode.is_empty() { crate::profile::announce_arm("OK_HEAD_DETAIL_TAKEN_OFF", &mode); }
            let color = me_color.unwrap_or(tint);
            // **rgb from the tint, alpha 1** -- "multiply by the tint" and "use the tint as the texture" are
            // not the same thing, and the difference is alpha: the normal path multiplies a *white* PNG
            // (`tint_png`, alpha 1) while `solid_png(color)` would take alpha from the colour field, and the
            // program reads `o0.w = _MainTex.a` (`ForgeEyeWhiteLodProgram.inl:32`), not `_Color.a`. On the twelve
            // cards every `eyeline_color.a` / `skin_color.a` is 1.0, so this is byte-for-byte the same today --
            // it is written this way because the one it differs on is a card nobody has in hand yet.
            // **解析不到贴图时这一层不画了**（使用者 2026-12-15 定的，**刻意偏离原作**）。
            //
            // 原作在这个条件下是把贴图拿掉（`ChaControl.cs:3458/:3489` 的 `SetTexture(property, null)`），
            // 而它画出来是**一整片槽色**：眼线的槽色是 (0,0,0) ⇒ **半张脸从眉下黑到颧骨**。
            // 那是原作的行为，不是 bug —— 卡指名的 mod 真的不在这棵树里（c07 那张卡要的
            // `moderchan.CharamakerSupportMOD` 不在 KK 树的 86 个 zipmod 里）。
            // **而使用者要的是「别那样」**：整合後三条线都不能有眼框那片黑。
            //
            // 最小血量的做法是**写一张全透明的小图**，不是跳过部件：
            //   `o0.w = _MainTex.a`（`ForgeEyeWhiteLodProgram.inl:32`）⇒ alpha 0 ⇒ **这一层不显示**，
            //   而部件、材质、renderer、骨架全部照旧 ⇒ **结构一点没动**，影响面只有这一条路。
            //   跳过部件会动到 `push_meshes` 那一侧的结构（数量、索引、後续查找），範围大得多。
            //
            // **範围只有「解析不到」这一条路**：解析到真贴图的卡完全不经过这里（c01 就是），
            // 所以它必须逐像素不变。**而缺口照报**：`OK absent mods:` 那条黄字不动
            // —— 画面乾淨，但使用者仍然要知道缺了什麼。**画面安静不等於没事发生。**
            //
            // `OK_HEAD_DETAIL_SOLID=1` 回到旧行为（照旧画那片实色），那是这一条的反面测试。
            // **而「不画」只给眼线这一族，眉毛照旧画实色。**
            //
            // 这一段的 `drawn_line` 同时管 `eyeline` 与 `mayuge`，第一版两个一起改成透明，
            // 结果量出来 **c12 的眉毛整条不见了**（6,235 px）：
            // 一条实色的眉毛**看起来就是眉毛**，那不是「眼框那片黑」那种一眼就知道坏掉的东西
            // —— 而验收标准自己写着 **c12 要逐像素不变**，那条标准就是在说这件事。
            // 使用者要的是**眼眶那片黑别画**，不是「把所有解析不到的头部细节都抹掉」。
            let solid = std::env::var("OK_HEAD_DETAIL_SOLID").is_ok_and(|v| v == "1")
                || ln.contains("mayuge");
            let written = if mode == "notint" { [1.; 4] }
                else if solid { [color[0], color[1], color[2], 1.] }
                else { [0.; 4] };
            mesh.texture_png = crate::unity::solid_png(written, 8, 8);
            // Through `profile::line` (stderr **and** `ffi_log`), not a bare `eprintln!`: this is now a
            // product-path line, and the shoot reads the reader's own log, where a raw stderr write never
            // arrives (2026-12-11, the pain-point line spent a measurement on exactly that).
            // **措辞要跟着行为走**：这一行原本写「替成 shader 宣告的不透明白乘槽色」，而眼线那一支
            // 现在写的是**全透明**（眉毛才还是实色）⇒ 照旧的话会在 log 里说一件没发生的事。
            // `written` 本身就分得出是哪一种，所以让它自己说。
            crate::profile::line(format!(
                "ok-extract: head detail {ln} cat={cat} id={id}: {} -- written={written:?} \
                 tint={tint:?} me_color={me_color:?} source={}",
                if written[3] == 0.0 {
                    "**unresolved => not drawn (deliberate deviation from the original)**"
                } else { "substituted the slot colour as an opaque solid" },
                if mode.is_empty() { "default for the drawn-line families" } else { mode.as_str() }));
            // **And `_Color` goes back to white, because the colour is now IN the texture.**
            //
            // This is a defect my own cut introduced (`9bfcf169b`): the eye-line branch above writes
            // `_Color = eyelineColor` on the draw material and does **not** return, so a part that then
            // takes this substitution gets the same colour a second time -- once as the texture's own
            // value here, once as the material's multiplier -- and the picture comes out `color^2`
            // (0.35 squared is 0.12, not 0.35). That regime is the *default* for the stroke and the brow
            // (`drawn_line` above), so it is not a corner: it is every card whose eye-line texture the
            // original takes off, which the ledger counts as 8 of the 12 reference cards. The comment at
            // the head of this arm already said this family does not leave `_Color` on the draw material;
            // the cut did not read it (2026-12-12).
            if let Some(mat) = mesh.mat.as_mut() {
                mat.colors.insert("_Color".to_string(), [1., 1., 1., 1.]);
            }
            return;
        }
    }
    let Some(entry) = face_detail_entry_for_property(vanilla, mod_catalog, card, guid_index, cat, id, property) else {
        return;
    };
    let bases: Vec<String> = keys.iter().map(|k| entry.info(k)).filter(|s| !s.is_empty() && s != "0").collect();
    let names = detail_names(&entry, &keys, ln.contains("eyeline"), card.head_id);
    if (entry.main_ab.is_empty() || entry.main_ab=="0" || names.is_empty()) && cat==414 {
        // ChangeTexture assigns null for the list's explicit zero selection.
        // main_nose / toon_nose_lod0 default MainTex is black; its coverage
        // is zero. Keep that result instead of the prefab's grey placeholder.
        mesh.texture_png=crate::unity::solid_png([0.;4],8,8);
        if let Some(png)=&mesh.texture_png {crate::live_face::leave_thin(png,png,&mesh.name,false,false,false,None);}
        return;
    }
    if names.is_empty() {
        return;
    }
    let name_refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
    let direct = ln.contains("mayuge") || ln.contains("eyebrow") || ln.contains("eyeline");
    let texture = if ln.contains("hitomi") {
            // Compose directly from decoded source rows. Re-encoding a 4K/8K
            // flipped PNG before writing a 512 RT duplicates the costly work.
            runtime_row_source_with_color_space(game_root,&entry,&entry.main_ab,&name_refs)
                .or_else(||png_from_list_entry(game_root,&entry,&name_refs,head_texs,body_texs).map(|png|{
                    let cs=face_base_color_space(game_root,Some(&entry),bases.first().unwrap_or(&entry.main_tex),&png);
                    (png,false,cs)
                }))
    } else {
        let png=if direct{direct_catalog_png(game_root,&entry,&name_refs)}
            else{png_from_list_entry(game_root,&entry,&name_refs,head_texs,body_texs)};
        png.map(|png|(if ln.contains("hitomi"){
            png_in_runtime_row_order(game_root,&entry,&entry.main_ab,&name_refs).unwrap_or(png)
        }else{png},false,None))
    };
    if let Some((png,source_flip,source_color_space)) = texture {
        if ln.contains("nose")
            || ln.contains("eyeline")
            || ln.contains("mayuge")
            || ln.contains("eyebrow")
        {
            // ChangeSettingEyebrow directly assigns the catalog Texture2D.
            // Decoding retains Unity's bottom row first; UE mesh coordinates
            // store 1-v, so png_in_runtime_row_order reversed those rows above.
            // Sideloader PNG overrides already use upload row order and remain
            // unchanged in that helper. MaterialEditor PNG replacements returned
            // above. Native GPU coverage verifies all three source paths; PNG
            // readback alone cannot identify the original texture provenance.
            let uses_eyeline_color = ln.contains("eyeline") && !ln.ends_with("_kage")
                && mesh.mat.as_ref().is_some_and(|m| m.shader.eq_ignore_ascii_case("Shader Forge/toon_eyew_lod0"));
            let source = crate::live_face::keeping().then(|| if direct { png.clone() } else { Vec::new() });
            let tinted = if uses_eyeline_color {
                // ChaControl assigns the catalog texture and sets _Color on the stroke material.
                // This shader already multiplies by _Color, so pass through the authored texels.
                png
            } else {
                let draw_tint = if is_kkuts { me_material_color(Some(&card.me_color), 0, "head", None, mesh, "color").unwrap_or(tint) } else { tint };
                crate::appearance::timings::measure("detail.tint",||crate::unity::tint_png(&png, draw_tint)).unwrap_or(png)
            };
            let flip = if direct {
                false
            } else {
                true
            };
            if let (Some(source), true) = (source, direct) {
                let texture = !uses_eyeline_color && !(is_kkuts && me_color.is_some());
                crate::live_face::leave_thin(&tinted, &source, &mesh.name, texture, ln.contains("eyeline") && me_color.is_none(), false, me_color.filter(|_| !texture && !uses_eyeline_color));
            }
            mesh.texture_png = if flip {
                flip_png_v(&tinted).or(Some(tinted))
            } else {
                Some(tinted)
            };
            // The nose: no colour of the card's in it (Material Editor's can be, on one of its own programs).
            if let (true, Some(drawn), false) = (ln.contains("nose"), &mesh.texture_png, is_kkuts && me_color.is_some()) {
                crate::live_face::leave_thin(drawn, drawn, &mesh.name, false, false, false, None);
            }
        } else if ln.contains("hitomi") && !ln.contains("02") {
            // `ctCreateEyeW` is `cf_m_eyewhite_create` and `RebuildTextureAndSetMaterial`
            // Blits into the RT (ChaControl.cs:10758 / CustomTextureCreate.cs:186).
            // The source `cw_t_sirome_kage_*` keeps the white oval at the top; the
            // RT the sclera mesh samples has it at the bottom. Same V flip as face.
            let source_linear=source_color_space==Some(0);
            let bake_start=Instant::now();
            let baked = bake_eye_white_create_rt(&png, card.white_base_color, card.white_sub_color, source_linear,source_flip)
                .inspect(|drawn| crate::live_face::leave_white(drawn, &png, &mesh.name, source_linear, source_flip))
                .or_else(|| white_on_black_alpha(&png, tint));
            if std::env::var_os("OK_APPEARANCE_PROFILE").is_some(){eprintln!("APPEARANCE_PROFILE phase=eye_white_bake part={} png_bytes={} source_size={:?} ms={:.3}",mesh.name,png.len(),png.get(16..24).map(|b|(u32::from_be_bytes(b[..4].try_into().unwrap()),u32::from_be_bytes(b[4..].try_into().unwrap()))),bake_start.elapsed().as_secs_f64()*1000.);}
            mesh.texture_png = baked;
            if mesh.texture_png.is_some() { mark_runtime_main_texture(mesh); }
        } else if ln.contains("hitomi") {
            let iris_started=Instant::now();
            let right = ln.contains("_r");
            let pi = card.pupils[usize::from(right)].clone();
            let grad = eye_gradient_png(game_root, vanilla, mod_catalog, card, guid_index, pi.grad_mask_id,right);
            let hl_up = if card.hl_up_id != 0 {
                load_catalog_png(
                    game_root,
                    vanilla,
                    mod_catalog,
                    Some(card),
                    guid_index,
                    410,
                    card.hl_up_id,
                    "EyeHiUpTex",
                    head_texs,
                    body_texs,
                )
            } else {
                None
            };
            let hl_down = if card.hl_down_id != 0 {
                load_catalog_png(
                    game_root,
                    vanilla,
                    mod_catalog,
                    Some(card),
                    guid_index,
                    411,
                    card.hl_down_id,
                    "EyeHiDownTex",
                    head_texs,
                    body_texs,
                )
            } else {
                None
            };
            if std::env::var("OK_EYEDUMP").is_ok() {
                for (n, b) in [
                    ("iris", Some(&png)),
                    ("grad", grad.as_ref()),
                    ("hlup", hl_up.as_ref()),
                    ("hldown", hl_down.as_ref()),
                ] {
                    if let Some(bytes) = b {
                        let _ = std::fs::write(format!("eyedump_{n}.png"), bytes);
                    }
                }
            }
            if std::env::var("OK_EYEDIAG").is_ok() {
                eprintln!(
                    "ok-extract: EYEDIAG {} hl_up_id={} up={} hl_down_id={} down={} grad={} grad_id={} pupilWHXY=({:.2},{:.2},{:.2},{:.2})",
                    mesh.name,
                    card.hl_up_id,
                    hl_up.as_ref().map(|b| b.len()).unwrap_or(0),
                    card.hl_down_id,
                    hl_down.as_ref().map(|b| b.len()).unwrap_or(0),
                    grad.as_ref().map(|b| b.len()).unwrap_or(0),
                    pi.grad_mask_id,
                    card.pupil_width,
                    card.pupil_height,
                    card.pupil_x,
                    card.pupil_y
                );
                for (cat, id, key) in [
                    (410, card.hl_up_id, "EyeHiUpTex"),
                    (411, card.hl_down_id, "EyeHiDownTex"),
                    (409, pi.grad_mask_id, "ColorMaskTex"),
                ] {
                    let v = vanilla.get(cat, id);
                    let vein = v
                        .map(|e| (e.main_ab.clone(), e.info(key), e.main_tex.clone()));
                    let m = mod_catalog.get(cat, id);
                    let mein = m
                        .map(|e| (e.main_ab.clone(), e.info(key), e.main_tex.clone()));
                    eprintln!(
                        "ok-extract: EYECAT cat={cat} id={id} key={key} vanilla={vein:?} mod={mein:?}"
                    );
                }
            }
            if std::env::var_os("OK_APPEARANCE_PROFILE").is_some(){eprintln!("APPEARANCE_PROFILE phase=iris_inputs part={} ms={:.3}",mesh.name,iris_started.elapsed().as_secs_f64()*1000.);}
            let color_started=Instant::now();
            // Carry the selected Texture2D import flag with its bytes. The iris
            // rows below are flipped for the create RT, so a second byte-identity
            // lookup after that flip cannot recover the source colour space.
            let mut source_linear=source_color_space==Some(0);
            let png=if source_flip {flip_runtime_blit_v(png)} else {png};
            if std::env::var_os("OK_APPEARANCE_PROFILE").is_some(){eprintln!("APPEARANCE_PROFILE phase=iris_color_space part={} ms={:.3}",mesh.name,color_started.elapsed().as_secs_f64()*1000.);}
            let under=ksox_overlay_png(card,outfit,if right {9}else{7});
            let plain=(under.is_some()&&crate::live_face::keeping()).then(||png.clone());
            let (png,plain_linear)=(png,source_linear);
            let (png,now_linear)=iris_over_its_underlay(png,source_linear,under.as_deref(),crate::clothes_texture::ksox_size_limit_mult_active());
            source_linear=now_linear;
            let bake_started=Instant::now();
            let baked_highlights = if head_uses_eye_draw(mesh) { [None, None] } else { [hl_up.as_deref(), hl_down.as_deref()] };
            mesh.texture_png = bake_iris_with_space(
                &png,
                &pi,
                grad.as_deref(),
                baked_highlights[0],
                baked_highlights[1],
                card.hl_up_color,
                card.hl_down_color,
                card.hl_up_y,
                card.hl_down_y,
                source_linear,
            );
            let baked = mesh.texture_png.is_some();
            if !baked { mesh.texture_png = rgb_on_black_alpha(&png); }
            if std::env::var_os("OK_APPEARANCE_PROFILE").is_some(){eprintln!("APPEARANCE_PROFILE phase=iris_bake part={} ms={:.3}",mesh.name,bake_started.elapsed().as_secs_f64()*1000.);}
            if let Some(base)=mesh.texture_png.take() {
                let over=ksox_overlay_png(card,outfit,if right {10}else{8});
                let laid=over.as_deref().and_then(|overlay|composite_overlay(&base,overlay));
                let over=over.filter(|_|laid.is_some());
                let drawn=laid.unwrap_or(base);
                if baked {
                    crate::live_face::leave_iris(&drawn,plain.as_deref().unwrap_or(&png),&mesh.name,grad.as_deref(),baked_highlights,plain_linear,under.as_deref(),over.as_deref());
                }
                mesh.texture_png=Some(drawn);
                mark_runtime_main_texture(mesh);
            }
            let (scale, offset) = iris_uv_transform(
                card.pupil_width,
                card.pupil_height,
                card.pupil_x,
                card.pupil_y,
                right,
            );
            if std::env::var("OK_DIAG").is_ok() && !mesh.uvs.is_empty() {
                let (mut u0, mut u1, mut v0, mut v1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
                for uv in &mesh.uvs {
                    u0 = u0.min(uv[0]);
                    u1 = u1.max(uv[0]);
                    v0 = v0.min(uv[1]);
                    v1 = v1.max(uv[1]);
                }
                eprintln!(
                    "ok-extract: iris rawUV {} u[{u0:.4},{u1:.4}] v[{v0:.4},{v1:.4}]",
                    mesh.name
                );
            }
            apply_uv_st(&mut mesh.uvs, scale, offset);
            if diagnostics { crate::appearance::timings::measure("detail.log",||eprintln!(
                "ok-extract: iris UV {} scale={scale:?} offset={offset:?} pupil=({:.3},{:.3},{:.3},{:.3})",
                mesh.name, card.pupil_width, card.pupil_height, card.pupil_x, card.pupil_y
            )); }
        } else {
            // **The third `tint_png` call site in this file, and the one the eye lines actually take when
            // the card has no MaterialEditor main texture for them.** The other two are `:576` (the ME
            // main-texture branch, which bakes and then returns) and `:891` (labelled `detail.tint`,
            // gated on nose/brow -- the name that looks closest is not the one this part uses). Printing
            // the site is the only way to tell which half of the bake/neutralise contract applies to a
            // given card: c01 and c12 need not take the same one (2026-12-12).
            let before = mesh.texture_png.take();
            mesh.texture_png = crate::unity::tint_png(&png, tint);
            let rng = |p: &[u8]| crate::teximg::load_from_memory(p).ok().map(|i| {
                let rgba = i.into_rgba8();
                let (mut lo, mut hi) = (255u8, 0u8);
                for px in rgba.pixels() { if px[3] >= 128 { for c in 0..3 { lo = lo.min(px[c]); hi = hi.max(px[c]); } } }
                (lo, hi)
            });
            crate::profile::line(format!(
                "ok-extract: EYELINETINT site=head_body.rs:1052-else part={} material={} cat={cat} \
                 tint_in={tint:?} in_rgb={:?} out_rgb={:?} delivered_color={:?}",
                mesh.name, mesh.mat.as_ref().map_or("-", |m| m.name.as_str()),
                rng(&png), mesh.texture_png.as_deref().and_then(rng),
                mesh.mat.as_ref().and_then(|m| m.color("_Color"))));
            drop(before);
        }
        mesh.texture_name = entry.main_tex.clone();
        if diagnostics { crate::appearance::timings::measure("detail.log",||eprintln!(
            "ok-extract: face tex {} <- cat={cat} id={} ab={} asset={:?}",
            mesh.name, entry.id, entry.main_ab, names
        )); }
    }
}

/// `body_sex` is the **resolved body's** sex (crate::mods::body_sex_for_card), not the card's: the colour
/// mask is registered per body (`UncensorSelector.cs:1215/1217`), so a male card naming
/// `Default.Body.Female` composites with `cf_body_00_mc` -- the same name `extract.rs` wrote it under.
pub(crate) fn compose_body_texture(
    mesh: &mut ExtractedMesh,
    card: Option<&CardInfo>,
    skin: [f32; 4],
    sub: [f32; 4],
    body_texs: &[(String, Vec<u8>)],
    outfit: i32,
    body_sex: i32,
    paint: Option<&crate::body_paint::BodyPaint>,
) {let _spot=crate::profile::spot("compose_body_texture");
    // The same composite for the same inputs in every open of a view (crate::view_memo): the body mesh as it comes in
    // (its content, not only its outfit: a garment state may change it), the outfit, the colours and the textures.
    if !crate::okstrict::assembling() { return; }
    // The composite reads the card (its digest), the outfit (only for its KSOX body overlay), the colours, the body
    // textures and, only when those lack cf_body_00_t, the mesh's own texture; it writes the texture, its name and the
    // _MainTex runtime flag. Hashing the whole mesh for the key cost ~20 ms an open.
    // The key hashes the overlay and the body textures instead of naming the outfit: the outfits of a card mostly share
    // both, and each composited them again (~350 ms an outfit). Two CRC-32s (each half on its own, with the names and
    // lengths) hash them in a few ms.
    let key = {
        let mut h = [crc32fast::Hasher::new(), crc32fast::Hasher::new()];
        let mut add = |bytes: &[u8]| { let (a, b) = bytes.split_at(bytes.len() / 2); h[0].update(a); h[1].update(b); };
        for (name, bytes) in body_texs {
            add(name.as_bytes()); add(&(bytes.len() as u64).to_le_bytes());
            add(bytes);
        }
        if pick_named_png(body_texs, &["cf_body_00_t"]).is_none() { add(mesh.texture_png.as_deref().unwrap_or_default()); }
        let overlay = card.and_then(|card| card.ksox.get(&(crate::clothes_texture::ksox_overlay_coordinate(card, outfit, 3)?, 3)));
        add(b"overlay"); add(&(overlay.map_or(u64::MAX, |o| o.len() as u64)).to_le_bytes());
        add(overlay.map_or(&[][..], |o| o.as_slice()));
        let [a, b] = h;
        let h = ((a.finalize() as u64) << 32) | b.finalize() as u64;
        match card {
            Some(card) => format!("compose_body_texture|{:016x}|{skin:?}|{sub:?}|{h:016x}|{body_sex}", card.source_digest),
            None => format!("compose_body_texture|-|{skin:?}|{sub:?}|{h:016x}|{body_sex}"),
        }
    };
    let made = crate::view_memo(key, || {
        let mut made = ExtractedMesh { texture_png: mesh.texture_png.clone(), ..Default::default() };
        compose_body_texture_uncached(&mut made, card, skin, sub, body_texs, outfit, body_sex, paint);
        (made.texture_name.is_empty()).then_some(None).unwrap_or(Some((made.texture_png, made.texture_name)))
    });
    if let Some((png, name)) = made {
        mesh.texture_png = png;
        mark_runtime_main_texture(mesh);
        mesh.texture_name = name;
    }
}

fn compose_body_texture_uncached(
    mesh: &mut ExtractedMesh,
    card: Option<&CardInfo>,
    skin: [f32; 4],
    sub: [f32; 4],
    body_texs: &[(String, Vec<u8>)],
    outfit: i32,
    body_sex: i32,
    paint: Option<&crate::body_paint::BodyPaint>,
) {
    if !crate::okstrict::assembling() { return; }
    // ChaControl.CreateBodyTexture assigns cf_body_00_t and cf_body_00_mc
    // directly to the create material, with the card's skin colors.
    let authored = pick_named_png(body_texs, &["cf_body_00_t"]).map(|(_, b)| b);
    // **The other side of the texture comparison, before we touch it.** `OK_TEXSRC_DIR=<dir>` writes the game's
    // own `cf_body_00_t` as decoded, so the drawn strokes in it can be measured in the same unit as the composite
    // we hand UE (`OK_TEX_RELIEF`). Our composite reads deepest -7.7 while the reference *picture* reads -33.6,
    // and neither number decides anything until this one exists (2026-12-11).
    // The label says which of the three sources this actually is: a dump that silently held the solid-skin
    // fallback would answer "the original's texture is flat" with our own placeholder.
    if let Ok(dir) = crate::profile::var("OK_TEXSRC_DIR") {
        let origin = if authored.is_some() { "cf_body_00_t" }
            else if mesh.texture_png.is_some() { "mesh.texture_png (no cf_body_00_t here)" }
            else { "solid skin fallback (nothing authored)" };
        let bytes = authored.clone().or_else(|| mesh.texture_png.clone()).unwrap_or_default();
        let path = std::path::Path::new(&dir).join(format!("src-body-{}.png", mesh.name.replace(['/', '\\'], "-")));
        match std::fs::write(&path, &bytes) {
            Ok(()) => crate::profile::line(format!(
                "ok-extract: TEXSRC part={} origin={origin} bytes={} wrote={}",
                mesh.name, bytes.len(), path.display())),
            Err(e) => crate::profile::line(format!(
                "ok-extract: TEXSRC part={} write-failed={} err={e} (instrument failure, not a reading)",
                mesh.name, path.display())),
        }
    }
    let mut tex = authored
        .or_else(|| mesh.texture_png.clone())
        .or_else(|| crate::unity::solid_png(skin, 256, 256));
    let Some(mut png) = tex.take() else {
        return;
    };
    // The chain below (overlay flip, composite, create colours, Blit flip) handed PNG bytes from step to step: a
    // 2048 body was decoded and re-encoded four times, ~350 ms of an open, and each intermediate is unique to this
    // card so `png_transform_cache` only paid for hashing it. Decode once, chain on the image, encode once; the
    // per-texel arithmetic is the same code (the `_rgba` cores the PNG wrappers call).
    // Not while texture memos are recorded or replayed (ok-card-bake --memo tex, OK_CARD_MEMO=tex): those record the
    // per-transform cache entries this path does not go through.
    // OK_NO_CHAINED_BODY=1: every composite goes step by step through PNG (to compare with the chained path).
    if paint.is_some() || (!crate::memosnap::active(crate::memosnap::TEX) && !chained_body_off()) {
        if let Some(out) = compose_body_texture_chained(&png, card, skin, sub, body_texs, outfit, body_sex, paint) {
            mesh.texture_png = Some(out);
            mark_runtime_main_texture(mesh);
            mesh.texture_name = "cf_body_00_t".into();
            return;
        }
    }
    let mut body_source_srgb=false;
    // KSOX Hooks.OverlayBlitImpl paints BodyUnder on the Blit source before
    // Koikano/create_skinbody runs; the shader colors that composite together.
    if let Some(ov) = card.and_then(|c| ksox_overlay_png(c, outfit, 3)) {
        // Authored base PNG rows precede the final Blit V reversal, while
        // TextureContainer overlay PNG rows already match RT ReadPixels.
        let ov=flip_runtime_blit_v(ov);
        if let Some(composited) = composite_overlay_space(&png,&ov,false,true) {
            png = composited;body_source_srgb=true;
        }
    }
    let mask_name=if body_sex==0{"cm_body_00_mc"}else{"cf_body_00_mc"};
    if let Some((_, mask)) = pick_named_png(body_texs, &[mask_name]) {
        let nail = card.map(|c| c.nail_color).unwrap_or([1.0; 4]);
        if let Some(blended) = crate::unity::apply_body_create_colors_sampled(&png,&mask,skin,sub,nail,body_source_srgb) {
            png = blended;
        }
    } else if let Some(skinned) = crate::unity::overlay_skin_png(&png, skin) {
        png = skinned;
    }
    // Unlike the face compositor, this body path starts from the directly
    // decoded cf_body_00_t. Match the live Maker body's row orientation
    // before UE applies its Unity-to-UE V conversion.
    mesh.texture_png = Some(flip_runtime_blit_v(png));
    mark_runtime_main_texture(mesh);
    mesh.texture_name = "cf_body_00_t".into();
}

fn chained_body_off() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| std::env::var_os("OK_NO_CHAINED_BODY").is_some())
}

/// The steps of `compose_body_texture_uncached` on one decoded image: the same order, the same arithmetic and the
/// same PNG encoder as the step-by-step path, with no PNG between the steps. None where that path would have kept
/// the bytes it was given (a step that reports nothing), so the caller falls back to it.
fn compose_body_texture_chained(
    png: &[u8],
    card: Option<&CardInfo>,
    skin: [f32; 4],
    sub: [f32; 4],
    body_texs: &[(String, Vec<u8>)],
    outfit: i32,
    body_sex: i32,
    paint: Option<&crate::body_paint::BodyPaint>,
) -> Option<Vec<u8>> {
    let _spot = crate::profile::spot("compose_body_texture chained");
    let mut img = crate::teximg::load_from_memory(png).ok()?.into_rgba8();
    let mut body_source_srgb = false;
    if let Some(ov) = card.and_then(|c| ksox_overlay_png(c, outfit, 3)) {
        let mut over = crate::teximg::load_from_memory(&ov).ok()?.into_rgba8();
        // flip_runtime_blit_v on the overlay, in place.
        image::imageops::flip_vertical_in_place(&mut over);
        crate::clothes_texture::composite_overlay_rgba(&mut img, &over, false, true)?;
        body_source_srgb = true;
    }
    let mask_name = if body_sex == 0 { "cm_body_00_mc" } else { "cf_body_00_mc" };
    if let Some((_, mask)) = pick_named_png(body_texs, &[mask_name]) {
        let nail = card.map(|c| c.nail_color).unwrap_or([1.0; 4]);
        let mask = crate::teximg::load_from_memory(&mask).ok()?.into_rgba8();
        crate::unity::apply_body_create_colors_and_paint(&mut img, &mask, skin, sub, nail, body_source_srgb, paint)?;
    } else {
        crate::unity::overlay_skin_rgba(&mut img, skin);
    }
    image::imageops::flip_vertical_in_place(&mut img);
    encode_png(&img)
}

pub(crate) fn is_head_detail(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    if n == "cf_o_face" || n.contains("gag") {
        return false;
    }
    n.contains("eye")
        || n.contains("mayu")
        || n.contains("eyebrow")
        || n.contains("eyeline")
        || n.contains("tooth")
        || n.contains("tang")
        || n.contains("canine")
        || n.contains("noseline")
        || n.contains("nose")
        || n.contains("sirome")
        || n.contains("hitomi")
}

/// Mouth-pattern override (`FBSCtrlMouth`). Defaults to pattern 0
/// (`ChaFileStatus.mouthPtn` / `CvsDrawCtrl.ChangeMouthDefault`).
/// `OK_MOUTH_PTN=off` (or `-1`) uses `neutral_fbs_weight` instead.
pub(crate) fn mouth_ptn_override() -> Option<usize> {
    match std::env::var("OK_MOUTH_PTN") {
        Ok(s) => {
            let t = s.trim().to_ascii_lowercase();
            if t == "off" || t == "-1" {
                None
            } else {
                Some(t.parse::<usize>().unwrap_or(0).min(4))
            }
        }
        Err(_) => Some(0),
    }
}

/// Open amount (percent) for `mouth_ptn_override`.
/// Default 80: pattern 0 smile (`def_cl`/`def_op`) with mouth open.
/// `OK_MOUTH_OPEN` 0–100.
pub(crate) fn mouth_open_percent() -> f32 {
    std::env::var("OK_MOUTH_OPEN")
        .ok()
        .and_then(|s| s.trim().parse::<f32>().ok())
        .unwrap_or(80.0)
        .clamp(0.0, 100.0)
}

/// Parts the card preview never shows, matching StudioEditor's
/// `KoikatsuMaterialConverter.ShouldHide`: tears, gag eyes, the shadow caster,
/// the male/female genital parts and the separate open-mouth teeth/tongue
/// (the neutral mouth is closed and drawn by the face mesh/blendshapes).
pub(crate) fn is_genital_display_mesh(name: &str) -> bool {
    // Separate penis and scrotum renderers. The condom (o_gomu) stays hidden.
    is_penis_mesh(name) || is_balls_mesh(name)
}

pub(crate) fn is_penis_mesh(name: &str) -> bool {
    matches!(name.to_ascii_lowercase().as_str(), "o_dankon" | "cm_o_dan00")
}

pub(crate) fn is_balls_mesh(name: &str) -> bool {
    matches!(name.to_ascii_lowercase().as_str(), "o_dan_f" | "cm_o_dan_f")
}

/// UncensorSelector.SetSkinColor builds a create-RT from the part's main
/// texture and color mask, then assigns that RT as the draw `_MainTex`.
/// The separate genital mesh has no such RT today, so it samples black.
pub(crate) fn paint_uncensor_genital_mesh(
    mesh: &mut ExtractedMesh,
    bundle: &crate::unity::ParsedBundle,
    matches: &[crate::mods::UncensorColorMatch],
    skin: [f32; 4],
    sub: [f32; 4],
    nail: [f32; 4],
) -> bool {
    let Some(part) = matches.iter().find(|item| item.object.eq_ignore_ascii_case(&mesh.name))
        .or_else(|| (matches.len() == 1).then(|| &matches[0])) else { return false };
    let Some(main) = bundle.texture_png_named(&part.main_tex) else { return false };
    let Some(mask) = bundle.texture_png_named(&part.color_mask) else { return false };
    let Some(painted) = crate::unity::apply_body_create_colors_sampled(&main, &mask, skin, sub, nail, false) else { return false };
    mesh.texture_png = Some(flip_runtime_blit_v(painted));
    mark_runtime_main_texture(mesh);
    mesh.texture_name = part.main_tex.clone();
    if mesh.mat.is_none() {
        mesh.mat = bundle.material_named(&part.material);
    }
    true
}

/// What `paint_uncensor_genital_mesh` painted this part from, for the reader's live edits (`live_body`). None: it is not
/// an uncensor's, or was not painted.
pub(crate) fn uncensor_genital_inputs(game_root: &Path, card: &CardInfo, mesh: &ExtractedMesh) -> Option<crate::live_body::Inputs> {
    let (kind, explicit) = if is_penis_mesh(&mesh.name) { (crate::mods::UncensorGenitalKind::Penis, card.penis_guid.as_deref()) }
        else { (crate::mods::UncensorGenitalKind::Balls, card.balls_guid.as_deref()) };
    let seed = card.birth_day.wrapping_add(card.personality).wrapping_add((card.voice_pitch * 100.0) as i32);
    let (source, bytes) = crate::mods::uncensor_genital_for_card(game_root, kind, explicit, card.sex, seed)?;
    let matches = &source.color_matches;
    let part = matches.iter().find(|item| item.object.eq_ignore_ascii_case(&mesh.name)).or_else(|| (matches.len() == 1).then(|| &matches[0]))?;
    if part.main_tex != mesh.texture_name { return None; }
    let bundle = crate::unity::parse_bundle_cached(bytes);
    Some(crate::live_body::Inputs { base: bundle.texture_png_named(&part.main_tex)?, mask: Some(bundle.texture_png_named(&part.color_mask)?),
        under: None, over: None, painted: false, paint: None })
}

pub(crate) fn adopt_uncensor_genitals(
    sources: &mut Vec<ExtractedMesh>,
    game_root: &Path,
    card: &CardInfo,
    kind: crate::mods::UncensorGenitalKind,
    is_kind: fn(&str) -> bool,
    seed: i32,
    skin: [f32; 4],
    sub: [f32; 4],
    nail: [f32; 4],
    replaced_body: bool,
    outfit: i32,
) {
    if !sources.iter().any(|mesh| is_kind(&mesh.name)) { return; }
    // The installed uncensor's painted meshes follow from the card, the kind, the seed and the colours: once per view
    // (every open of a conversion painted them again, ~15 ms; every outfit's first open, ~0.25 s). The outfit's skin
    // draw settings are material values only, set on each open's copy.
    let painted = crate::view_memo(format!("uncensor_genitals|{:016x}|{kind:?}|{seed}|{skin:?}|{sub:?}|{nail:?}", card.source_digest),
        || uncensor_genitals_painted(game_root, card, kind, is_kind, seed, skin, sub, nail))
        .map(|meshes| meshes.into_iter().map(|mut mesh| { apply_native_skin_draw_settings(game_root, &mut mesh, card, outfit, true); mesh }).collect::<Vec<_>>());
    match painted {
        None => {
            if !replaced_body {
                let before = sources.len();
                sources.retain(|mesh| !is_kind(&mesh.name));
                if sources.len() != before {
                    eprintln!("ok-extract: removed vanilla {kind:?} meshes; no non-mosaic uncensor is installed");
                }
            } else {
                eprintln!("ok-extract: {kind:?} uncensor was not found; the body mesh is unchanged");
            }
        }
        Some(painted) if painted.is_empty() => { if !replaced_body { sources.retain(|mesh| !is_kind(&mesh.name)); } }
        Some(painted) => {
            sources.retain(|mesh| !is_kind(&mesh.name));
            sources.extend(painted);
        }
    }
}

/// The installed uncensor's meshes of this kind painted for the card (None: no uncensor of it installed), without the
/// outfit's skin draw settings.
#[allow(clippy::too_many_arguments)]
fn uncensor_genitals_painted(game_root: &Path, card: &CardInfo, kind: crate::mods::UncensorGenitalKind, is_kind: fn(&str) -> bool,
    seed: i32, skin: [f32; 4], sub: [f32; 4], nail: [f32; 4]) -> Option<Vec<ExtractedMesh>> {
    let explicit = match kind {
        crate::mods::UncensorGenitalKind::Penis => card.penis_guid.as_deref(),
        crate::mods::UncensorGenitalKind::Balls => card.balls_guid.as_deref(),
    };
    let (source, bytes) = crate::mods::uncensor_genital_for_card(game_root, kind, explicit, card.sex, seed)?;
    let bundle = crate::unity::parse_bundle_cached(bytes);
    bundle.configure_game_references(game_root);
    // The installed uncensor's meshes before painting are the same for every card (~0.25 s to extract each time).
    type Memo = std::sync::Mutex<std::collections::HashMap<(PathBuf, u64, Option<std::time::SystemTime>, String, String), std::sync::Arc<Vec<ExtractedMesh>>>>;
    static MESHES: std::sync::OnceLock<Memo> = std::sync::OnceLock::new();
    let stamp = crate::gamefs::metadata(&source.zipmod).ok();
    let memo_key = (source.zipmod.clone(), stamp.as_ref().map_or(0, |m| m.len()), stamp.as_ref().and_then(|m| m.modified().ok()),
        source.file.clone(), source.asset.clone());
    let cached = stamp.is_some()
        .then(|| MESHES.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner()).get(&memo_key).cloned()).flatten();
    let meshes: Vec<ExtractedMesh> = match cached {
        Some(meshes) => (*meshes).clone(),
        None => {
            let (meshes, _) = bundle.meshes_for_maindata(&source.asset);
            let mut memo = MESHES.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
            if memo.len() >= 16 { memo.clear(); }
            memo.insert(memo_key, std::sync::Arc::new(meshes.clone()));
            meshes
        }
    };
    let mut painted = Vec::new();
    for mut mesh in meshes {
        if mesh.positions.is_empty() || !is_kind(&mesh.name) { continue; }
        if !paint_uncensor_genital_mesh(&mut mesh, &bundle, &source.color_matches, skin, sub, nail) {
            eprintln!("ok-extract: {kind:?} mesh {} has no color-match skin", mesh.name);
            continue;
        }
        if let Some(mat) = mesh.mat.as_mut() {
            mat.floats.insert("_linetexon".into(), if card.body_draw_add_line { 1.0 } else { 0.0 });
        }
        eprintln!(
            "ok-extract: {kind:?} {} guid={} display={} tex={} verts={}",
            mesh.name, source.guid, source.display_name,
            mesh.texture_png.as_ref().map_or(0, Vec::len), mesh.positions.len()
        );
        painted.push(mesh);
    }
    if painted.is_empty() { eprintln!("ok-extract: {kind:?} uncensor {} had no paintable mesh", source.guid); }
    Some(painted)
}

pub(crate) fn is_hidden_part(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    let mouth_open = mouth_ptn_override().is_some()
        && mouth_open_percent() > 0.0
        && (n == "cf_o_canine" || n == "cf_o_tooth" || n == "o_tang");
    if mouth_open || crate::profile::var("OK_GPU_SKIN").ok().as_deref() == Some("1") {
        if n == "cf_o_canine" || n == "cf_o_tooth" || n == "o_tang" {
            return false;
        }
    }
    if mouth_open {
        return false;
    }
    // `OK_SHOW_MOUTH` also reveals o_mnpa/o_mnpb (the separate mouth meshes
    // StudioEditor hides) to check whether they cover the face's mouth cavity.
    if std::env::var("OK_SHOW_MOUTH").is_ok() && (n == "o_mnpa" || n == "o_mnpb") {
        return false;
    }
    n.starts_with("cf_o_namida_")
        || n.starts_with("cf_o_gag_eye_")
        || n.contains("highlight_")
        || n.contains("height bar")
        || n.contains("silhouette")
        || n == "background"
        || n == "o_shadowcaster"
        || n == "o_dankon"
        || n == "o_dan_f"
        || n == "cm_o_dan00"
        || n == "cm_o_dan_f"
        || n == "o_gomu"
        || n == "o_mnpa"
        || n == "o_mnpb"
        || n == "n_dankon"
        || n == "cf_o_canine"
        || n == "cf_o_tooth"
        || n == "o_tang"
}

#[cfg(test)]
mod head_detail_reported_categories {
    /// **The card-facing missing-GUID list must cover the head-detail族.** Measured 2026-12-11: on the twelve KK
    /// reference cards nine have at least one `head detail …: the mod is not installed` line (13 lines in all), and
    /// **c12's eyebrow is gone from the picture while the 14 gap rows named it zero times** -- the categories here
    /// never reach `catalog_textures`'s reporting branch (c12 has `catalog resolve` lines for cat 401 and 403 only).
    /// The branch at `:465` now reports them; this pins the mapping that decides *which* categories exist at all,
    /// so a renamed mesh or a dropped arm cannot silently take a class out of the list.
    ///
    /// Pure: no card, no game, no bundle. Liveness: all four must be found, or the loop asserted nothing
    /// (reverse-armed 2026-12-11: pointing one row at the wrong cat makes this red and **names** that row).
    #[test]
    fn every_head_detail_category_is_still_reachable_by_name() {
        let card = crate::card::CardInfo::default();
        let expected: [(&str, i32); 4] = [
            ("cf_o_mayuge", 406),       // 眉毛
            ("cf_o_eyeline", 412),      // 上眼线
            ("cf_o_eyeline_low", 413),  // 下眼线
            ("cf_o_noseline", 414),     // 鼻线
        ];
        let mut found = 0;
        for (mesh, cat) in expected {
            let spec = super::head_detail_source_spec(&card, mesh)
                .unwrap_or_else(|| panic!("`{mesh}` no longer maps to a head-detail source at all: the \
                    missing-GUID list loses that whole class without this test saying so"));
            assert_eq!(spec.0, cat, "`{mesh}` now resolves category {} instead of {cat}: the row the player \
                gets would name the wrong category, and `absent_mod_takes_the_id_off` would answer about it",
                spec.0);
            found += 1;
        }
        assert_eq!(found, 4, "the loop checked {found} of 4 head-detail categories");
    }
}

#[cfg(test)]
mod tongue_weight_diag {
    use crate::gamefs::GamePath;

    /// **痛点 #6 的那一格**（计划 §12：「舌头网格的顶点权重实际挂在哪几根骨」，
    /// 而**它决定第 6 条做不做**）。
    ///
    /// 先量的理由：`cf_j_tang`／`tongue` 的骨骼在整棵 `src` 里**一个都没有**
    /// （活性证明：同一把尺量 `cf_j_head` 有 3 个档）—— 但那只说明**我们没有**，
    /// 不说明**原作有没有**。舌头在原作是靠一根自己的骨动，还是整块挂在下巴／头上，
    /// 是两件完全不同的工作量。
    ///
    /// `cargo test --release --lib tongue_weight_diag -- --ignored --nocapture`
    #[test]
    #[ignore = "需要本机的卡片"]
    fn diag_which_bones_the_tongue_mesh_is_weighted_to() {
        let mut cards: Vec<std::path::PathBuf> = Vec::new();
        for n in 1..=6 { cards.push(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../Content/CharacterCards/CrowdAPNG/C{n:03}.png"))); }
        for card in &cards {
            if !card.ok_is_file() { eprintln!("TONGUE card={} missing", card.display()); continue }
            let Ok(session) = crate::oklib::open_test_card(card, 0) else {
                eprintln!("TONGUE card={} open failed", card.display()); continue };
            let name = card.file_name().unwrap().to_string_lossy().to_string();
            // **骨名表要跟著 `part.skel_kind` 走**（1 身体／2 头）：第一版我一律用 `bind_body`，
            // 於是舌头的 246 个顶点「全挂在 cf_s_forearm02_L（左前臂）」、牙齿挂「左大腿」——
            // 那不是读数，那是**拿错了索引空间**。索引对不上时读出来的名字照样像真的，
            // 这正是「不可以从行为反推」的同一个坑。
            let body = crate::skel_export::bind_body(&session);
            let head = crate::skel_export::bind_head(&session);
            let mut any = false;
            for part in session.parts.iter() {
                // 原作的舌头网格叫 `o_tang`；嘴里那几块一起列出来，才知道舌头是不是单独一块。
                let lower = part.name.to_ascii_lowercase();
                if !(lower.contains("tang") || lower.contains("tongue") || lower.contains("tooth")) { continue }
                any = true;
                let Some(skel) = (match part.skel_kind { 1 => body.as_ref(), 2 => head.as_ref(), k => {
                    println!("TONGUE {name} part={} skel_kind={k} (neither body nor head)", part.name); None } }) else { continue };
                let names = &skel.names;
                // 每根骨承了多少顶点（权重 > 0）与权重合计，由大到小。
                let mut per_bone = std::collections::BTreeMap::<String, (usize, f32)>::new();
                for j in 0..part.rest_positions.len() {
                    let (Some(idx), Some(w)) = (part.bone_idx.get(j), part.weights.get(j)) else { continue };
                    for (b, weight) in idx.iter().zip(w) {
                        if *weight <= 0. { continue }
                        let Some(n) = names.get(*b as usize) else { continue };
                        let e = per_bone.entry(n.clone()).or_insert((0, 0.));
                        e.0 += 1; e.1 += *weight;
                    }
                }
                let mut rows: Vec<_> = per_bone.into_iter().collect();
                rows.sort_by(|a, b| b.1.1.partial_cmp(&a.1.1).unwrap_or(std::cmp::Ordering::Equal));
                let top: Vec<String> = rows.iter().take(6)
                    .map(|(n, (c, w))| format!("{n}:{c}v/{w:.1}")).collect();
                println!("TONGUE {name} part={} role={} skel_kind={} verts={} bones_in_skel={} bones_used={} top=[{}]",
                    part.name, part.role, part.skel_kind, part.rest_positions.len(), names.len(), rows.len(), top.join(" "));
            }
            if !any { println!("TONGUE {name} no mouth part matched (tang/tongue/tooth)"); }
        }
    }
}

#[cfg(test)]
mod face_detail_srgb_tests {
    /// The face's detail mask stands in for the original's composited sRGB RenderTexture, so its sRGB bit is
    /// the one thing this gate asserts; the brow arm is here because the cut is scoped to the face on purpose.
    #[test]
    fn the_faces_detail_mask_is_sampled_srgb_and_only_the_faces() {
        let mut face = crate::unity::ExtractedMesh { name: "cf_O_face".into(), ..Default::default() };
        face.detail_mask_png = Some(vec![0u8; 4]);
        face.runtime_textures.insert("_DetailMask".into(), [1, 0, 0, 0, 3]);
        super::mark_face_detail_mask_srgb("cf_o_face", &mut face);
        assert_eq!(face.runtime_textures.get("_DetailMask"), Some(&[1, 0, 0, 1, 3]),
            "the face's detail mask has to be sampled sRGB (the original's is a composited sRGB RT), and the \
             filter/wrap/mip the source asked for have to survive untouched");

        // No entry at all is how it arrived unflagged in the first place.
        let mut bare = crate::unity::ExtractedMesh { name: "cf_O_face".into(), ..Default::default() };
        bare.detail_mask_png = Some(vec![0u8; 4]);
        super::mark_face_detail_mask_srgb("cf_o_face", &mut bare);
        assert_eq!(bare.runtime_textures.get("_DetailMask").map(|s| s[3]), Some(1));

        // A brow is a different material with its own mask: the original does not composite it, so leaving it
        // alone is the point of the scope, not an oversight.
        let mut brow = crate::unity::ExtractedMesh { name: "cf_O_mayuge".into(), ..Default::default() };
        brow.detail_mask_png = Some(vec![0u8; 4]);
        brow.runtime_textures.insert("_DetailMask".into(), [1, 0, 0, 0, 3]);
        super::mark_face_detail_mask_srgb("cf_o_mayuge", &mut brow);
        assert_eq!(brow.runtime_textures.get("_DetailMask"), Some(&[1, 0, 0, 0, 3]),
            "only the face was measured on both sides; flipping the rest needs their own pair of readings");

        // And a face with no mask must not gain an entry out of nothing.
        let mut empty = crate::unity::ExtractedMesh { name: "cf_O_face".into(), ..Default::default() };
        super::mark_face_detail_mask_srgb("cf_o_face", &mut empty);
        assert!(empty.runtime_textures.get("_DetailMask").is_none());
    }

    /// And that the head path still calls it -- the unit test above stays green on a build where nobody does.
    ///
    /// The needle is spliced from two halves on purpose. The first version of this gate wrote the call out as
    /// one literal, and `include_str!` of this very file then found *the assertion's own string* -- so the gate
    /// passed on a tree where the call site had been deleted (caught by its reverse arm, 2026-12-12). A gate
    /// that reads the file it lives in can end up testing itself; splitting the literal is what stops it.
    /// **And the site that actually writes the entry at open, which is a different one.**
    ///
    /// The first version of this cut only marked inside `resolve_head_detail_texture`. The head *details* go
    /// through that; the face does not, at open -- so the mesh the part was built from still carried srgb=0,
    /// the reader drew the old picture, and **both of this module's other gates were green while it did**
    /// (2026-12-12). The mark now sits where `unity::attach_material_texs` writes the entry, which is the one
    /// place the face's mask cannot avoid.
    ///
    /// **A gate cannot close the rest of this.** "The bit is on the mesh" is what these tests can see; "the
    /// bit reached the texture UE created" needs a session, a game tree and the reader, and the thing that
    /// answers it is the `rt=[… srgb… ]` field on the `DETAILMASK` line plus `OK_MATERIAL_BINDING_AUDIT`'s
    /// `srgb=` in the reader's log. So this class of cut is not done when the gates are green -- it is done
    /// when someone has read one of those two lines.
    #[test]
    fn the_binding_site_marks_it() {
        let needle = concat!("mark_face_detail_mask_srgb_map(&scope, true, &mut ", "m.runtime_textures)");
        assert!(include_str!("../src/unity.rs").contains(needle),
            "the face's detail mask is marked sRGB where its entry is written (unity::attach_material_texs); \
             without it the open path hands UE a linear mask and only the reader's log says so");
    }

    #[test]
    fn the_head_path_still_marks_it() {
        let needle = concat!("mark_face_detail_mask_srgb(&", "ln, mesh);");
        assert!(include_str!("head_body.rs").contains(needle),
            "resolve_head_detail_texture has to keep marking the face's detail mask; without the call the \
             card renders with a linear mask again and nothing errors -- the face just comes out too dark");
    }
}
