//! The open: a card (and outfit) to an `OkSession`, stage by stage (OK_PROFILE names the stages). Being split into
//! per-stage functions (Docs/OK_EXTRACT_REFACTOR_PLAN.md); the items it uses live in the crate root.
use super::*;

/// The face's main mesh `_NormalMap` record (ledger 264-27). The head family's (`mark_native_runtime_normal_texture`
/// for a non-matcap slot: `[1,w,w,1,1]`), because the face's bytes are the same kind: the author's sRGB picture,
/// bit-identical to the original's RT dump. `#[track_caller]` so the writer label names this call site's caller.
#[track_caller]
pub(crate) fn mark_face_normal_srgb(mesh: &mut ExtractedMesh) {
    mark_native_runtime_normal_texture(mesh, "_NormalMap");
}

/// Whether the body's normal map rows are flipped before upload. Its own bundle map: **yes** (`Graphics.Blit`
/// reverses our decoder's row direction). A card's MaterialEditor override: **no**, the same
/// `flip_rows = !overridden` as every other MaterialEditor override path (`head_body.rs`, `push.rs`,
/// `accessories.rs`). Until 2026-12-04 the body flipped the override too, so it sampled it upside down against
/// the ME `_MainTex`: c01's two vertical lines were the map's alpha-0 gaps between islands (F group,
/// `cf10e0390`; ERROR_LOG 2026-12-04).
///
/// `OK_ME_BODY_NORMAL_NOFLIP=0` brings the old flip back, which is **the opposite sense from before this
/// change**: the switch used to be the opt-in for not flipping, and not flipping is now the default. It is kept
/// under the same name so the two trees have one switch, and because what a shot taken under it needs to say is
/// "the old row order", whichever side of the default that is.
///
/// This is a function rather than an expression inside the job because the arms' gate has to measure **the arm
/// selection**, not a hardcoded `true`: a gate that keeps comparing `rows(_, false, true)` against
/// `rows(_, false, false)` would go on passing after the default moved, while the claim in its name
/// ("the three arms are three different pictures") had stopped being about the arms at all.
pub(crate) fn body_normal_flip_rows(from_material_editor: bool) -> bool {
    !from_material_editor || std::env::var("OK_ME_BODY_NORMAL_NOFLIP").is_ok_and(|v| v == "0")
}

/// The card's MaterialEditor `DetailMask` for the body. MaterialEditor holds a card texture as sRGB (it loads it into a
/// `Texture2D` without `linear`, `ImageHelper.cs:83` (KK)), so the sampler decodes it once, as the head's ME masks
/// already were (`head_body.rs`, `mark_material_editor_texture`). Until 2026-12-08 this slot's record was removed
/// instead, and a slot with no record takes the UE call site's default, which is linear: c06's mask reached the shader
/// undecoded, G/B 32/26 of 255 brighter than the original's (9 of the 12 KK reference cards hold this override).
pub(crate) fn apply_me_body_detail_mask(mesh: &mut ExtractedMesh, png: Vec<u8>) {
    mesh.detail_mask_png = Some(png);
    crate::catalog_textures::mark_material_editor_texture(mesh, "_DetailMask");
}

/// **The door on an `exType` we do not support** -- a separate function so its firing can be gated: a
/// door whose opening was never tested is a door nobody has opened. See the call site in
/// `extract_session_from_info` for why a risk with denominator 0 gets one at all.
pub(crate) fn unsupported_ex_type_warning(card: &crate::card::CardInfo) -> Option<String> {
    (card.ex_type != 0).then(|| format!("ok-extract: UNSUPPORTED exType={} (sex={}): KK branches on \
        `sex == 0 && exType == 1` in 35 places and we port one of them, so this character is drawn as \
        the ordinary male and parts of it will be wrong. Please report this card.",
        card.ex_type, card.sex))
}

/// Runtime APNG editing already owns the exact current card metadata. Reuse
/// the same extraction pipeline without saving a temporary source PNG or
/// resolving a stale filename/SQL card cache. The path is report provenance
/// only; neither extraction nor accessory context creation depends on it.
pub(crate) fn extract_session_from_info(
    game_root:&Path,card_path:Option<&Path>,outfit:i32,out_dir:Option<&Path>,
    mut parsed_card:Option<CardInfo>,
)->Result<crate::session::OkSession,String>{
    if !game_root.join("abdata").ok_is_dir(){
        return Err(crate::no_abdata(game_root));
    }
    if let Some(card)=parsed_card.as_mut() { card.abm=crate::abmx::for_outfit(&card.abm,outfit.max(0) as usize); }
    if let Some(card)=parsed_card.as_mut(){crate::mods::apply_strip_all_migrations(game_root,card);}
    // Its own line, and **not** inside `apply_strip_all_migrations`: that one returns early both when the migration
    // config is off and when the card carries no resolve at all, and a card with no resolve at all is exactly the
    // card this step is for. `辉夜大小姐想让我告白 - 四宫辉夜.png` has none -- every item of hers is a bare id -- so
    // called from in there it never ran for the one card it was written for (2026-12-17). The original's
    // `CompatibilityResolve` is likewise independent of `Sideloader.MigrationEnabled`.
    if let Some(card)=parsed_card.as_mut(){crate::mods::apply_compatibility_resolve(game_root,card);}
    // What the card says (CardInfo::source_digest): with the outfit and a mesh, the key of its rig (rig_memo).
    let card_digest = parsed_card.as_ref().map(|card| card.source_digest);
    // Missing slots are collected per card (a conversion opens every outfit and garment state and wants them all
    // together, reported once each); another card starts a fresh list, or a reader would go quiet about the second
    // card's slots because the first card had the same ids.
    if let Some(digest) = card_digest { crate::outfit_gaps::begin_card(digest); }
    // The GUID-index refusal lines are a per-card budget, not a per-process one (`modsindex::begin_card_refusals`).
    crate::modsindex::begin_card_refusals_for(card_digest);
    // Per card too: which archives this open really read, for the one line it prints at the end.
    crate::gamefs::begin_card_archives();
    crate::oklib::begin_card_body();
    let rig_key = |what: &str, mesh: &ExtractedMesh| card_digest.map(|d| format!("{d:016x}|{outfit}|{what}|{}|{}", mesh.name, mesh.path_id));
    if game_root.join("require_complete_mods").ok_is_file() {
        if let Some(card)=parsed_card.as_ref() {
            let wanted:std::collections::HashSet<String>=card.resolves.iter().map(|r|r.mod_id.clone()).filter(|g|!g.is_empty()).collect();
            let found=crate::mods::find_guids(&game_root.join("mods"),Some(&wanted));
            let mut missing:Vec<_>=wanted.into_iter().filter(|g|!found.contains_key(g)).collect();missing.sort();
            if !missing.is_empty(){return Err(format!("missing adjacent zipmod GUIDs: {}",missing.join(", ")));}
            // Body descriptor GUIDs belong to the selector registry, not the
            // package manifest registry. Use the same resolver as extraction.
            if let Some(g)=card.body_guid.as_deref().filter(|g|!g.is_empty()&&!matches!(*g,"Default.Body.Female"|"Default.Body.Male")) {
                if crate::mods::uncensor_body_for_card(game_root,Some(g),card.sex).is_none() {
                    return Err(format!("missing adjacent zipmod body descriptor: {g}"));
                }
            }
        }
    }
    // Within one view (a card pack mounted: a conversion, or an OK card opened again) the entries answer the same, so
    // what an earlier open of it extracted is kept: a conversion opens every outfit, and outfits 1.. extracted outfit
    // 0's accessories again. Their reads were recorded by that first open into the same pack. Any other open starts
    // afresh (begin_load still clears on a changed reference signature).
    let view = crate::oklib::mounted_pack_identity();
    // Her own answers are part of the view too: two children of the same parents carry no pack of their own and open
    // from their parents', so the pack identity above is equal while the answers differ (`mounted_answers_identity`).
    let epoch = format!("{}|{view}|{}|{}|{}", game_root.display(), crate::oklib::mounted_answers_identity(),
        crate::oklib::mounted_pack_mods_identity(), crate::dbone::dynamic_bones_fix_enabled(game_root));
    let previous = ENTRY_EPOCH.with(|e| e.replace(epoch.clone()));
    if view.is_empty() || previous != epoch { clear_entry_memo(); }
    let _view_memo = crate::ViewMemoScope::begin();
    crate::unity::references::begin_load(game_root);
    let t_all = Instant::now();
    crate::profile_mark_open_start(t_all);
    // OK_PROFILE: the per-slot stage timings (appearance::timings) of this open too.
    let stages = std::env::var_os("OK_PROFILE").map(|_| crate::appearance::timings::Capture::begin());
    let mut t = Instant::now();
    if let Some(dir) = out_dir {
        std::fs::create_dir_all(dir).map_err(|e| format!("mkdir: {e}"))?;
        if let Ok(rd) = crate::gamefs::read_dir(dir) {
            for entry in rd.flatten() {
                let p = entry.path();
                if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                    if matches!(ext, "obj" | "png" | "json") {
                        let _ = std::fs::remove_file(p);
                    }
                }
            }
        }
    }
    let mut session_parts: Vec<crate::session::SessionPart> = Vec::new();
    // KK_CopyChaBodyMat targets: (card property, renderer GameObject names, customRenderQueue).
    let mut copy_body_targets: Vec<(String, Vec<String>, i32)> = Vec::new();
    let mut active_shoe_meta: Option<(String, String, String)> = None;
    let mut manifest = Manifest::default();
    manifest.clothes_states = crate::unity::clothes_states();
    // The card's own `ChaFileStatus.shoesType` (per game), not a flat 1: `card::worn_shoes_type` quotes the rule.
    manifest.shoes_type = parsed_card.as_ref().map_or_else(crate::unity::requested_shoes_type, |c| crate::card::worn_shoes_type(c));
    if let Some(c) = parsed_card.as_ref() {
        // Which shoe is worn is not visible from the drawn part alone (both slots are category 112), and reading it
        // off the wrong slot is how card 08's 上履き came out as another game's sneaker. One line, every open.
        eprintln!("ok-extract: shoes slot {} ({}: saved shoesType {}, inner id {}, outer id {})",
            manifest.shoes_type, if c.marker.trim() == "【KoiKatuChara】" { "KK" } else { "KKS" },
            c.status_shoes_type, c.clothes_ids.get(7).copied().unwrap_or(-1), c.clothes_ids.get(8).copied().unwrap_or(-1));
    }
    let mut parts: Vec<ManifestPart> = Vec::new();
    let mut skin_tint = [0.78, 0.56, 0.46, 1.0];
    let mut skin_sub = skin_tint;
    profile_tick("parse_card", t);
    t = Instant::now();
    // `OK_EYES_OPEN_MAX`：**只给诊断用的覆写**（与 `OK_MOUTH_PTN`／`OK_FBS_DEFCL` 同族）。
    // 2026-12-11：要把「rig 的贡献」与「开眼 morph 的贡献」分开，必须能把开眼设成 0；
    // **而在测试里直接 store 这个 atomic 没有用** —— 这一行在开卡流程里会把它覆盖回去
    // （两组读数一模一样就是这样来的，而我靠「两组都印」当场看出来）。
    let eyes_open_max = std::env::var("OK_EYES_OPEN_MAX").ok()
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or_else(|| parsed_card.as_ref().map_or(1.0, |c| c.eyes_open_max));
    EYES_OPEN_MAX_BITS.store(
        eye_controller_open_max(eyes_open_max).to_bits(),
        std::sync::atomic::Ordering::Relaxed,
    );
    EYEBROW_OPEN_MAX_BITS.store(
        parsed_card.as_ref().map_or(1.0,|c| c.eyebrow_open_max).clamp(0.0,1.0).to_bits(),
        std::sync::atomic::Ordering::Relaxed,
    );
    if let Some(c) = parsed_card.as_ref() {
        skin_tint = c.skin_color;
        skin_sub = c.skin_sub_color;
        if std::env::var("OK_DIAG").is_ok() {
            eprintln!("ok-extract: card eyesOpenMax={}", c.eyes_open_max);
            // **那兩層高光的位置參數**（2026-12-12）。`head_body.rs:54-55` 把它們換成
            // `lerp(0.1, -0.1, hl_*_y)`，而那個結果就是 `eye_gaze::apply` 裡那個與視線無關的
            // 固定 y 偏移 —— 而參考那一側量到我們的亮點固定高約 9.5 列（≈0.045 UV），
            // 而 ±0.1 的跨距正好蓋得住它（0.045 對應 `hl_*_y ≈ 0.275`）。
            // ⇒ 而 0.5 有兩種身分：**卡片真的寫中點**，或**那個 key 不在而這裡回退**（`:2653`）
            //   —— 所以要分辨它，得去參考那一側讀 `hlUpY`／`hlDownY`。這一行把我們的那一半交出來。
            eprintln!("ok-extract: card highlight up=({}, {}) down=({}, {}) \
                [0.5 is also this parser's fallback, so 0.5 does not say the card carries it]",
                c.hl_up_x, c.hl_up_y, c.hl_down_x, c.hl_down_y);
        }
    }

    let ListsStage { vanilla, ramp_png, mods_dir, mod_catalog, guid_index, selected_clothes,
        selected_top_subparts, selected_hair_gloss, clothes_scope: _clothes_scope, prefetch_guard: _prefetch_guard } =
        lists_stage(game_root, &mut parsed_card, outfit, out_dir, &mut manifest)?;
    // The face composite and the masks her top cuts, on the pool while the body and head are read (early_pictures).
    let _early_pictures = crate::early_pictures::start(game_root, parsed_card.as_ref(), &vanilla, &mod_catalog, &guid_index, outfit);
    let mod_catalog = &*mod_catalog;
    profile_tick("lists+mods+guids", t);
    check_preempted()?; // a background warm gives way to the card the user opens
    t = Instant::now();
    // The base bundles' body and head (base_bundles_stage): the same in every open of a view, whatever the outfit or
    // garment states (crate::view_memo); the card's fields it reads are in the key. What it reads was recorded by the
    // view's first open.
    let base_key = parsed_card.as_ref().map_or_else(String::new, |card|
        format!("{}|{}|{}|{:?}", card.sex, card.head_id, card.eyes_blink, card.resolves));
    let BaseStage { head_from_list_adopted, body_bundle, skin_material_bundle, vanilla_head_bundle, body_meshes, mut body_skel,
        mut body_texs, pv_config, eye_look_config, parsed_head, head_texs, head_main, head_shape_keys,
        mut head_skel, head_meshes, head_mouth_patterns, head_eye_patterns, head_eyebrow_patterns,
        head_face_settings, foreground_queues, head_eye_materials, mut head_fbs_sources, mut body_rest, body_dynamics, body_colliders,
        mut clothes_dynamics, head_rest, } =
        crate::view_memo(format!("base_bundles_stage|{}|{}|{base_key}", game_root.display(), mods_dir.display()),
            || base_bundles_stage(game_root, &parsed_card, &vanilla, &guid_index, &mods_dir))?;
    // **The head the card names is not always the head drawn**, and the face texture must follow the geometry:
    // every consumer of the head's list row (the face composite, the skin source, the makeup) reads this one
    // value rather than deciding for itself (CardInfo::head_mod_not_drawn).
    if !head_from_list_adopted {
        if let Some(card) = parsed_card.as_mut() {
            if card.resolves.iter().any(|r| r.category_no == 100) {
                crate::ok_log!("ok-extract: the head mod this card names is not drawn; its face textures come \
                    from the vanilla head's row too");
                card.head_mod_not_drawn = true;
            }
        }
    }
    profile_tick("load_base_bundles", t);
    check_preempted()?;
    t = Instant::now();
    let collider_settings = crate::dbone::game_colliders::Settings::load(game_root);
    let collider_overrides = parsed_card.as_ref().map_or(crate::dbone::game_colliders::CardOverrides::default(), |c| c.collider_overrides);
    // Every part loaded below warms its DynamicBones against her colliders, as LoadCharaFbxData assigns them (push.rs).
    // OK_OPEN_COLLIDERS=0: the old warm-up without them, for before/after comparisons.
    let _open_colliders = (std::env::var("OK_OPEN_COLLIDERS").ok().as_deref() != Some("0"))
        .then(|| crate::push::open_colliders(body_colliders.clone(), collider_settings.resolve(false, collider_overrides)));
    eprintln!(
        "ok-extract: body texs={} names={:?} head meshes={}",
        body_texs.len(),
        body_texs
            .iter()
            .map(|(n, b)| format!("{n}:{}", b.len()))
            .collect::<Vec<_>>(),
        head_meshes.len()
    );
    let correct = crate::shape::load_correct_info(game_root);
    let (sex, type_bone, nip_rate) = parsed_card
        .as_ref()
        .map(|c| (c.sex, c.type_bone, c.nip_stand_rate))
        .unwrap_or((0, 0, 0.0));
    // The card's own body identity, which no other line prints: KK forces a male card's
    // `shapeValueBody[0]` (= 身長, `ChaFileDefine.cs:264-266`) to `exType != 0 ? 1 : 0.6` and
    // ignores the stored value (`ChaControl.cs:5184-5186`, `:5235-5237`), and we do not. Without
    // `exType` and the stored slider next to each other, "the card happens to store the forced
    // value" and "we apply the forced value after all" are the same reading.
    if let Some(card) = parsed_card.as_ref() {
        // `resolveCats` is the denominator for every "the card records no GUID for this category"
        // claim: a category missing from the card's resolve set and a category our parser never
        // keeps read the same at the use site. It decides whether a mod id in a 4xx (texture)
        // category can be resolved at all. (2026-12-04, cat 420 id 400.)
        let mut cats: Vec<i32> = card.resolves.iter().map(|r| r.category_no).collect();
        cats.sort_unstable();
        cats.dedup();
        crate::profile::line(format!("ok-extract: card body identity sex={} exType={} \
            shapeBody0={:?} shapeBodyLen={} detailId={} detailPower={:.3} resolves={} \
            resolveCats={:?}",
            card.sex, card.ex_type, card.shape_body.first(), card.shape_body.len(),
            card.body_detail_id, card.body_detail_power, card.resolves.len(), cats));
        // **A door on a state we do not support, loud, even though its denominator is 0.**
        //
        // KK branches on `sex == 0 && exType == 1` in **35** places (KKS 47; counted form-agnostically,
        // because KKS writes the Yoda form `1 == base.exType` and a `sex == 0 && exType == 1` grep gave
        // KK 35 / KKS 0 -- a zero beside a non-zero reads exactly like "this tree does not have it").
        // We port **one** of them (`material_editor.rs`). On this installation's shipping path nothing
        // produces such a card: `CustomScene.typeEx` is assigned nowhere in the main build, the only two
        // sites that pass a non-zero (`HSceneProc.cs:1285`, `HTest.cs:719`, both KK) carry no chaFile,
        // and `ChaControl.cs:226` (KKS `:241`) forces 0 for females. So the risk has **denominator 0**.
        //
        // It still gets a door, because `typeEx` is a **public** field and this ecosystem is Harmony
        // patches: "nothing on the shipping path produces it" is not "it can never exist". Without this
        // line, the day one arrives all 34 unported gates are wrong at once and nothing says a word --
        // the same shape as a scan that must FAIL when it cannot parse, rather than pass quietly.
        //
        // **This is not a substitute for porting those 34**: they are still missing. It only means they
        // will not be missing silently.
        if let Some(warning) = unsupported_ex_type_warning(card) { crate::profile::line(warning); }
    }
    let mut body_head_scale = [1.0f32; 3];
    if let (Some(sk), Some(card)) = (body_skel.as_mut(), parsed_card.as_ref()) {
        if !card.shape_body.is_empty() && std::env::var("OK_NOSHAPE").is_err() {
            // **We keep the card's 身長, and that is measured, not assumed.** KK's code forces a male card's
            // `shapeValueBody[0]` to `exType != 0 ? 1 : 0.6` in three independent places (`ChaControl.cs`
            // `:5184-5186` set, `:5236-5239` send to `sibBody`, `:239` rewrite the stored value) -- and applying
            // that made us wrong: on the reference machine's CharaStudio, c12 (`chaM_001`) is drawn at the card's
            // own value. Measured side by side with an orthographic camera (B 線 264-269-F, 2026-12-12): ear to
            // ear 391 px in the original against 393 px for this code, while forcing 0.6 gave 375 px and dropped
            // the crown by 230 px. So those three sites are real but do not run on the path that draws her --
            // most likely because `exType` is not 0 there, which is the one branch that makes the original leave
            // the stored value alone. **Do not re-apply this without measuring the original first** (§AR145).
            body_head_scale = crate::shape::apply_body_shape(
                game_root,
                sk,
                &card.shape_body,
                &correct,
                sex,
                type_bone,
                nip_rate,
            );
        }
    }
    let head_correct = 1.0 / (1.0 + correct.get(2).map(|c| c.scl[1]).unwrap_or(0.0));
    match head_skel.as_mut() {
        Some(sk) => {
            if let Some(card) = parsed_card.as_ref() {
                if !card.shape_face.is_empty() {
                    // The Face Fixes override ships the fixed skeleton/meshes but
                    // no shape animation, so fall back to the vanilla bundle's
                    // `cf_anmShapeHead_00` (the game keeps using it).
                    crate::shape::apply_head_shape_keys(
                        sk,
                        &head_shape_keys,
                        &card.shape_face,
                        body_head_scale,
                        head_correct,
                        type_bone,
                    );
                }
            }
            crate::pose::assigned_weights_remap(sk);
            // ABM/ABMX head modifiers are part of the card and applied by the
            // game to the head skeleton (`OK_NO_ABM_HEAD` disables for A/B).
            if std::env::var("OK_NO_ABM_HEAD").is_err() {
                if let Some(card) = parsed_card.as_ref() {
                    let names: Vec<String> =
                        card.abm.iter().map(|b| b.name.clone()).collect();
                    let base = crate::pose::capture_baseline(sk, &names);
                    crate::pose::apply_abm(sk, &card.abm, 0, &base);
                    // The eye chain after the HEAD's ABMX, which is the stage the other side's
                    // probe reads: its multi-frame sampling found a second writer landing a few
                    // frames after the bones appear. Placed here and not after the body's
                    // `apply_abm`: that one runs on a skeleton with no eye bones at all, which a
                    // first attempt proved by printing ABSENT 360 times rather than a wrong
                    // number (2026-12-12).
                    crate::shape::dump_eye_bones(sk, "post-abmx-head");
                }
            }
            if std::env::var("OK_DIAG").is_ok() {
                for n in [
                    "cf_J_FaceRoot",
                    "cf_J_Nose_tip",
                    "cf_J_Eye_rz_L",
                    "cf_J_MouthBase_ty",
                    "a_n_head",
                    "a_n_headflont",
                    "a_n_headtop",
                    "a_n_headside",
                    "cf_J_Mayu_ty",
                    "cf_J_ChinLow",
                    "cf_J_Chin_Base",
                    "cf_J_Chin_s",
                    "cf_J_ChinTip_Base",
                    "cf_J_FaceLow_sx",
                ] {
                    if let Some(m) = sk.world_tf(n) {
                        let local = sk.tfs.values().find(|t| t.name == n);
                        eprintln!(
                            "ok-extract: HEADBONE {n} world={:?} wscl={:?} local_pos={:?} local_scl={:?} parent={}",
                            crate::pose::mat_pos(&m),
                            crate::pose::world_scale_pub(&m),
                            local.map(|t| t.pos),
                            local.map(|t| t.scale),
                            local.and_then(|t| t.parent).and_then(|p| sk.tfs.get(&p)).map(|t| t.name.as_str()).unwrap_or("")
                        );
                    }
                }
                let rw = sk.root_world();
                eprintln!(
                    "ok-extract: HEADBONE root pos={:?} scl={:?}",
                    crate::pose::mat_pos(&rw),
                    crate::pose::world_scale_pub(&rw)
                );
            }
        }
        None => eprintln!("ok-extract: no head skeleton"),
    }
    // The face SMR skeleton is pruned to its 45 bones; the game remaps hair
    // prefabs onto the head's full bone tree (cf_J_hairF_top / cf_J_hairB_top),
    // which carries the head-shape scale. Build that full skeleton once and
    // skin the hair against it (see the hair branch in `rig_mesh`).
    let head_full_rest = parsed_head.skeleton_full_named("cf_J_hairF_top");
    let mut head_full_skel = head_full_rest.clone();
    if let Some(sk) = head_full_skel.as_mut() {
        if let Some(card) = parsed_card.as_ref() {
            if !card.shape_face.is_empty() {
                crate::shape::apply_head_shape_keys(
                    sk,
                    &head_shape_keys,
                    &card.shape_face,
                    body_head_scale,
                    head_correct,
                    type_bone,
                );
            }
            // Hair is skinned against this full head tree, while face parts
            // use p_cf_head_bone above. ABMX runs on the shared objHeadBone in
            // Unity, so both reconstructions must receive the same modifiers.
            if std::env::var("OK_NO_ABM_HEAD").is_err() {
                let names: Vec<String> = card.abm.iter().map(|b| b.name.clone()).collect();
                let base = crate::pose::capture_baseline(sk, &names);
                crate::pose::apply_abm(sk, &card.abm, 0, &base);
            }
        }
        if std::env::var("OK_DIAG").is_ok() {
            eprintln!(
                "ok-extract: head_full_skel names={} hairF={} hairF_scl={:?}",
                sk.names.len(),
                sk.index_of("cf_J_hairF_top").is_some(),
                sk.world_tf("cf_J_hairF_top")
                    .map(|m| crate::pose::world_scale_pub(&m))
            );
        }
    }
    profile_tick("shape_body+head", t);
    check_preempted()?; // a background warm gives way to the card the user opens
    t = Instant::now();
    // ChaControl: InitShapeBody(objBodyBone) then AssignedWeights then AnimPlay(Fmannequin_00).
    if let Some(sk) = body_skel.as_mut() {
        crate::pose::assigned_weights_remap(sk);
        let abm_names: Vec<String> = parsed_card
            .as_ref()
            .map(|c| c.abm.iter().map(|b| b.name.clone()).collect())
            .unwrap_or_default();
        // The dump reference is the neutral T-pose.  Stand_D_00 is a Maker
        // animation, and applying it here moves March's body vertices by up to
        // 54 cm from the captured mesh.  A named pose remains opt-in for pose
        // previews; the card alone does not request one.
        let pose = std::env::var("OK_POSE").ok().filter(|_| crate::profile::var("OK_NOPOSE").is_err());
        let scene = std::env::var("OK_POSE_SCENE").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        let (arm, hand) = if let Some(state) = pose.as_ref() {
            let shaped = sk.clone();
            crate::anim::apply_clip_at(game_root, sk, state, f32::MAX);
            crate::shape::apply_body_shape_always(sk, &shaped);
            crate::anim::clip_limb_corrections_mode(game_root, state, scene)
        } else {
            (true, true)
        };
        crate::pose::log_limb_correction_flags(pose.as_deref().unwrap_or(""), scene, arm, hand);
        // KK applies the limb corrections to **a high-poly female only**: `ChaControl.cs:577`,
        // `if (base.hiPoly && base.sex == 1)`, with 0.92 and 0.9 both inside that `if`. Both session paths
        // already carry the `sex == 1` half (`session.rs:2923`, `:3271`); this one, the card-open path, did
        // not, so a male card got the female forearm 0.92 and hand 0.9. Measured on c12 (male,
        // `cm_body_00_n`): the original's forearm is (1,1,1) and hand (1,1,1) while ours were 0.92 and
        // (1,0.9,0.9) -- B line against `KKMakerRef1204`, 2026-12-04. The earlier claim that the `sex` half
        // was moot for us "because we only match `cf_j_*`" was wrong: a male rig carries those names too.
        if crate::pose::limb_corrections_apply_to(sex, crate::entries::character_hi_poly()) {
            crate::pose::apply_scene_limb_size_corrections(sk, arm, hand);
        }
        if pose.as_ref().is_some_and(|state|
            crate::anim::clip_expression_bone_mode(game_root, state, scene))
            && std::env::var("OK_NOEXPR").is_err() {
            crate::pose::apply_expression_bone(sk);
        }
        // ABMX modifies each bone relative to its current (posed) local TRS
        // (`BoneModifier.Apply` runs after the Animator), so the baseline must be
        // captured AFTER the pose/expression pass, not before it.
        let abm_base = crate::pose::capture_baseline(sk, &abm_names);
        if let Some(card) = parsed_card.as_ref() {
            crate::pose::apply_abm(sk, &card.abm, 0, &abm_base);
            if std::env::var("OK_FINALIK").is_ok() {
                crate::finalik::apply_final_ik(
                    game_root,
                    &card.shape_body,
                    sk,
                    "Stand_D_00",
                    "p_cf_body_bone",
                );
            }
        }
    }
    profile_tick("pose+abm", t);
    check_preempted()?; // a background warm gives way to the card the user opens
    t = Instant::now();
    let mut t_mark = Instant::now();
    if let Some(b) = body_skel.as_ref() {
        eprintln!(
            "ok-extract: body tf cf_s_head={} HairParent={} a_n_hair_pony={}",
            b.world_tf("cf_s_head").is_some(),
            b.world_tf("cf_J_FaceUp_ty").is_some(),
            b.world_tf("a_n_hair_pony").is_some()
        );
    }
    if let Some(h) = head_skel.as_ref() {
        eprintln!(
            "ok-extract: head tf cf_J_FaceUp_ty={} a_n_hair_pony={} root_ok",
            h.world_tf("cf_J_FaceUp_ty").is_some(),
            h.world_tf("a_n_hair_pony").is_some()
        );
        if let Some(m) = bone_world(body_skel.as_ref(), Some(h), "cf_J_FaceUp_ty") {
            eprintln!(
                "ok-extract: HairParent world pos={:?} scl={:?}",
                crate::pose::mat_pos(&m),
                crate::pose::world_scale_pub(&m)
            );
        }
        if let Some(m) = h.world_tf("cf_J_FaceBase") {
            eprintln!(
                "ok-extract: FaceBase local-space world pos={:?} scl={:?}",
                crate::pose::mat_pos(&m),
                crate::pose::world_scale_pub(&m)
            );
        }
        if let Some(m) = h.world_tf("a_n_headtop") {
            eprintln!(
                "ok-extract: a_n_headtop pos={:?} scl={:?}",
                crate::pose::mat_pos(&m),
                crate::pose::world_scale_pub(&m)
            );
        }
        if let Some(m) = h.world_tf("a_n_headside") {
            eprintln!(
                "ok-extract: a_n_headside pos={:?} scl={:?}",
                crate::pose::mat_pos(&m),
                crate::pose::world_scale_pub(&m)
            );
        }
    }
    if std::env::var("OK_ATTACH").is_ok() {
        // Neck/head chain, to compare against the dump skeleton.json locals.
        if let Some(b) = body_skel.as_ref() {
            for n in [
                "cf_j_hips",
                "cf_j_spine01",
                "cf_j_spine02",
                "cf_j_spine03",
                "cf_j_neck",
                "cf_j_head",
                "cf_s_spine03",
                "cf_s_neck",
                "cf_s_head",
                "cf_j_thigh00_R",
                "cf_j_leg01_R",
                "cf_j_leg03_R",
                "cf_j_foot_R",
            ] {
                if let Some(tf) = b.tfs.values().find(|t| t.name == n) {
                    eprintln!(
                        "ok-extract: BODYLOCAL {n} pos={:?} rot={:?} scl={:?}",
                        tf.pos, tf.rot, tf.scale
                    );
                }
                if let Some(m) = b.world_tf(n) {
                    eprintln!(
                        "ok-extract: BODYWORLD {n} r0={:?} r1={:?} r2={:?}",
                        m[0], m[1], m[2]
                    );
                }
            }
        }
        // ChaReference.RefObjKey -> actual transform (matches the game
        // skeleton.json `referenceObjects` ground truth world positions).
        for rk in [
            "HeadParent",
            "HairParent",
            "a_n_head",
            "a_n_headflont",
            "a_n_headtop",
            "a_n_headside",
            "a_n_hair_pony",
            "a_n_hair_twin_L",
            "a_n_hair_twin_R",
            "a_n_neck",
            "a_n_megane",
            "a_n_nose",
            "a_n_mouth",
            "a_n_nip_R",
            "a_n_nip_L",
            "a_n_bust_f",
            "a_n_bust",
            "a_n_waist_f",
            "a_n_waist_b",
            "a_n_waist_R",
            "a_n_heel_R",
            "a_n_heel_L",
            "a_n_elbo_R",
            "a_n_leg_R",
            "a_n_shoulder_R",
            "a_n_shoulder_L",
            "a_n_arm_R",
            "cf_j_foot_R",
            "cf_j_foot_L",
            "cf_j_leg03_R",
            "cf_j_leg01_R",
            "cf_j_thigh00_R",
            "cf_s_thigh02_R",
        ] {
            let target = match rk {
                "HeadParent" => "cf_s_head",
                "HairParent" => "cf_J_FaceUp_ty",
                other => other,
            };
            if let Some(m) = bone_world(body_skel.as_ref(), head_skel.as_ref(), target) {
                eprintln!(
                    "ok-extract: ATTACH {rk} obj={target} pos={:?} scl={:?}",
                    crate::pose::mat_pos(&m),
                    crate::pose::world_scale_pub(&m)
                );
            }
        }
    }
    if std::env::var("OK_DIAG").is_ok() {
        if let Some(h) = head_skel.as_ref() {
            for tf in h.tfs.values() {
                if !tf.name.starts_with("cf_J_") {
                    continue;
                }
                eprintln!(
                    "ok-extract: HEADLOCAL {} {:.6} {:.6} {:.6} | {:.6} {:.6} {:.6}",
                    tf.name, tf.pos[0], tf.pos[1], tf.pos[2], tf.scale[0], tf.scale[1], tf.scale[2]
                );
            }
        }
    }
    let mut seen_meshes: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut body_mesh = body_skel
        .as_ref()
        .and_then(|s| pick_path(&body_meshes, "o_body_a", s.source_mesh))
        .cloned()
        .or_else(|| pick_named(&body_meshes, "o_body_a").cloned())
        .or_else(|| pick_largest(&body_meshes).cloned());
    profile_tick("body tf/pose prelude", t_mark); t_mark = Instant::now();
    // **The body's assets follow the resolved body's sex, not the card's** (crate::mods::body_sex_for_card:
    // UncensorSelector.cs:1209-1223 registers asset, material and colour mask per registered body, and :157
    // keeps a cross-sex GUID while Genderbender is allowed). c12 is a male card naming Default.Body.Female:
    // asking the card drew it as a male body under female clothes, and the female-UV OverBodyMask left its
    // belly uncovered, so the belly showed through both the shirt and the jacket (README/ERROR_LOG: §AR122).
    let body_sex = parsed_card.as_ref().map_or(1, |card|
        crate::mods::body_sex_for_card(&game_root, card.body_guid.as_deref(), card.sex));
    let mut replaced_body = false;
    let mut replacement_genitals: Vec<ExtractedMesh> = Vec::new();
    if let Some(card) = parsed_card.as_ref() {
        let nv = body_mesh.as_ref().map(|m| m.positions.len()).unwrap_or(0);
        if let Some((source, bytes)) =
            crate::mods::uncensor_body_for_card(&game_root,card.body_guid.as_deref(),card.sex)
        {
            let parsed=crate::unity::parse_bundle_ref(&bytes);
            parsed.configure_game_references(game_root);
            // The installed uncensor's skin textures and body meshes are the same for every card that uses it
            // (~0.25 s to decode each time); the card-shaped work below (skeleton merge, dynamics) still runs.
            type UncensorDecoded=(Vec<Option<Vec<u8>>>,Vec<ExtractedMesh>);
            static UNCENSOR_BODY:std::sync::Mutex<Option<(String,std::sync::Arc<UncensorDecoded>)>>=std::sync::Mutex::new(None);
            let stamp=crate::gamefs::metadata(&source.zipmod).ok();
            let memo_key=format!("{}|{}|{:?}|{}|{}|{}|{}",source.zipmod.display(),stamp.as_ref().map_or(0,|m|m.len()),stamp.as_ref().and_then(|m|m.modified().ok()),
                source.file,source.asset,source.main_texture,source.color_mask);
            let cached=UNCENSOR_BODY.lock().unwrap_or_else(|e|e.into_inner()).as_ref().filter(|(k,_)|stamp.is_some()&&*k==memo_key).map(|(_,d)|d.clone());
            let decoded=cached.unwrap_or_else(||{
                let d=std::sync::Arc::new((vec![parsed.texture_png_named(&source.main_texture),parsed.texture_png_named(&source.color_mask)],
                    parsed.meshes_for_maindata(&source.asset).0));
                *UNCENSOR_BODY.lock().unwrap_or_else(|e|e.into_inner())=Some((memo_key,d.clone()));
                d
            });
            // UncensorSelector's CreateBodyTexture transpiler redirects OOBase,
            // BodyMainTex and the sex-specific BodyColorMask, not just geometry.
            for (index,(name,alias)) in [(&source.main_texture,"cf_body_00_t"),
                (&source.color_mask,if source.sex==0{"cm_body_00_mc"}else{"cf_body_00_mc"})].into_iter().enumerate() {
                if let Some(png)=decoded.0[index].clone() {
                    let bytes=png.len();
                    body_texs.retain(|(n,_)|!n.eq_ignore_ascii_case(alias));
                    body_texs.push((alias.into(),png));
                    eprintln!("ok-extract: uncensor body skin {alias} <- {name} bytes={bytes} (vagina uses this uncensor texture, not the mosaic base)");
                } else {
                    eprintln!("ok-extract: uncensor body skin {name} missing from {}; vagina stays on the loaded body texture", source.file);
                }
            }
            let meshes=&decoded.1;
            if let Some(mut m) = meshes
                .iter()
                .filter(|m| m.name.eq_ignore_ascii_case("o_body_a") && !m.weights.is_empty())
                .max_by_key(|m| m.positions.len())
                .cloned()
            {
                // UncensorSelector replaces the body's mesh/rig, not the live
                // cf_m_body material. Keep the game's shader properties and
                // texture slots instead of inheriting the uncensor asset's
                // placeholder material (which loses _ShadowExtend, etc.).
                if let Some(base) = body_mesh.as_ref() {
                    if base.mat.is_some() {
                        m.mat = base.mat.clone();
                    }
                    if base.detail_mask_png.is_some() {
                        m.detail_mask_png = base.detail_mask_png.clone();
                        if let Some(settings) = base.runtime_textures.get("_DetailMask") {
                            m.runtime_textures.insert("_DetailMask".into(), *settings);
                        } else {
                            m.runtime_textures.remove("_DetailMask");
                        }
                    }
                    if base.line_mask_png.is_some() {
                        m.line_mask_png = base.line_mask_png.clone();
                    }
                    if base.normal_map_png.is_some() {
                        m.normal_map_png = base.normal_map_png.clone();
                    }
                }
                let nv2 = m.positions.len();
                if let Some(sk) = body_skel.as_mut() {
                    // RebindSkinning uses this replacement renderer's bones.
                    // A fixed SAC order cannot describe other installed bodies.
                    if let Some(source_skeleton)=m.smr_skel.as_ref() {
                        sk.merge_missing_tree_transforms(source_skeleton);
                        if let Some(rest)=body_rest.as_mut() {rest.merge_missing_tree_transforms(source_skeleton);}
                        let dynamics=parsed.dynamic_bones_for_skeleton(source_skeleton)
                            .with_game_fixes(game_root).without_bp_weight_zero(source_skeleton).retarget_body(source_skeleton,sk);
                        eprintln!("ok-extract: replacement body DynamicBone components={}",dynamics.len());
                        clothes_dynamics.extend(dynamics);
                    }
                    let names=&m.bone_names;
                    sk.set_bone_order(&names);
                    sk.include_tree_bones();
                    if let Some(rest) = body_rest.as_mut() {
                        rest.set_bone_order(&names);
                        rest.include_tree_bones();
                    }
                    eprintln!(
                        "ok-extract: body bones reordered to source renderer order={} first={:?}",
                        names.len(),
                        sk.names.iter().take(4).collect::<Vec<_>>()
                    );
                }
                eprintln!(
                    "ok-extract: uncensor body guid={} <- {} asset={} verts={nv2} (was {nv}) weights={}",
                    source.guid,source.file,source.asset,
                    m.weights.len()
                );
                body_mesh = Some(m);
                replaced_body = true;
                crate::oklib::note_card_body_replaced();
                replacement_genitals = meshes.iter()
                    .filter(|item| is_genital_display_mesh(&item.name))
                    .cloned()
                    .collect();
            }
        }
    }
    // o_body_a is not weighted to the penis chain. Append those bones before
    // the body is skinned so its existing indices stay put and the separate
    // penis mesh can bind by name. A replacement body that bakes the penis
    // into o_body_a contributes no extra meshes here.
    let mut genital_sources: Vec<ExtractedMesh> = if replaced_body {
        replacement_genitals
    } else if parsed_card.as_ref().is_some_and(|card| card.sex == 0) {
        body_meshes.iter().filter(|item| is_genital_display_mesh(&item.name)).cloned().collect()
    } else {
        Vec::new()
    };
    profile_tick("uncensor body", t_mark); t_mark = Instant::now();
    check_preempted()?; // a background warm gives way to the card the user opens
    if let Some(card) = parsed_card.as_ref() {
        let seed = card.birth_day.wrapping_add(card.personality)
            .wrapping_add((card.voice_pitch * 100.0) as i32);
        let nail = card.nail_color;
        // Read once, so the decision and the `visibleSonAlways=` column below are the **same value**, not two
        // reads of the same input (a log field that re-reads what it reports is the shape that bites).
        let visible_son = std::env::var("OK_VISIBLE_SON").ok();
        // Studio add or not: the caller's per-thread answer (`card::SonGateStudio`), read on this thread, which is
        // the thread that called the open. Read once for the same reason as above.
        let son_gate_studio = crate::card::son_gate_is_studio();
        // Whether each part shows is the card's and the configuration's answer, not something the presence of a
        // configured default decides (`mods::genital_displayed_with`, from the plugin's own `OnReload`).
        for (kind, is_kind, shown) in [
            (crate::mods::UncensorGenitalKind::Penis, is_penis_mesh as fn(&str) -> bool, card.display_penis),
            (crate::mods::UncensorGenitalKind::Balls, is_balls_mesh as fn(&str) -> bool, card.display_balls),
        ] {
            // **Says its three inputs, not just its answer.** Whether a card ends up with `o_dankon` depends on the
            // card's own `DisplayPenis`/`DisplayBalls` (absent on most cards), the character's sex, and the
            // installation's `Genderbender Allowed`; with none of them in the log, "it is drawn and the original
            // does not draw it" could not be narrowed to which of the three disagrees (B 線 2026-12-04, c12).
            // Two gates, not one. `DisplayPenis` is the plugin's; `fileStatus.visibleSonAlways` is the game's, and
            // Studio sets it false for a freshly added card (`card::son_is_drawn` quotes the whole chain). Card 12
            // says `DisplayPenis = true` and the original still draws no son, which neither `5bfc170b1` nor
            // `ff1679445` could explain: this is the third path.
            // Both kinds: `RefObjKey.S_Son` is the object named **`n_dankon`** (kk_decomp `ChaReference.cs:310`),
            // the node `o_dankon` and `o_dan_f` both hang under, so the one gate covers the scrotum too.
            // Both gates in one call, so the conjunction itself has a gate
            // (`mods::the_genital_shown_decision_needs_both_gates`).
            let displayed = crate::mods::genital_shown(
                &game_root, kind, card.sex, shown, visible_son.as_deref(), son_gate_studio);
            crate::profile::line(format!("ok-extract: uncensor {kind:?} displayed={displayed} sex={} card={} \
                genderbender={:?} visibleSonAlways={} studioAdd={son_gate_studio} candidates={}", card.sex,
                shown.map_or("-".to_owned(), |v| v.to_string()),
                crate::mods::uncensor_config_flag_of(&game_root, "Genderbender Allowed"),
                crate::card::son_is_drawn_with(visible_son.as_deref(), son_gate_studio),
                genital_sources.iter().filter(|m| is_kind(&m.name)).count()));
            if !displayed {
                genital_sources.retain(|mesh| !is_kind(&mesh.name));
                continue;
            }
            adopt_uncensor_genitals(
                &mut genital_sources, &game_root, card, kind,
                is_kind, seed, skin_tint, skin_sub, nail, replaced_body, outfit,
            );
        }
    }
    profile_tick("uncensor genitals", t_mark); t_mark = Instant::now();
    genital_sources.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
    if !genital_sources.is_empty() {
        let added = body_skel.as_mut().map(|sk| {
            genital_sources.iter().filter_map(|mesh| mesh.smr_skel.as_ref())
                .map(|part| sk.append_missing_tree_bones(part)).sum::<usize>()
        }).unwrap_or(0);
        let added_rest = body_rest.as_mut().map(|sk| {
            genital_sources.iter().filter_map(|mesh| mesh.smr_skel.as_ref())
                .map(|part| sk.append_missing_tree_bones(part)).sum::<usize>()
        }).unwrap_or(0);
        eprintln!("ok-extract: genital bones appended skeleton={added} rest={added_rest}");
    }
    let mut live_skin: Vec<crate::live_body::Left> = Vec::new();
    if let Some(mesh) = body_mesh.as_mut() {
        if let Some(bundle) = skin_material_bundle.as_ref() {
            if let Some(mat) = bundle.material_named(if body_sex==0 {"cm_m_body"}else{"cf_m_body"}) {
                if let Some(name) = mat.slot("_DetailMask") {
                    if let Some(png) = bundle.texture_png_named(name) {
                        mesh.detail_mask_png = Some(orient_raw_mask(png));
                        if let Some(sampling) = bundle.texture_sampling_named(name) {
                            mesh.runtime_textures.insert("_DetailMask".into(), [
                                sampling.filter, sampling.wrap_u, sampling.wrap_v,
                                i32::from(sampling.srgb), sampling.mip_count,
                            ]);
                        } else {
                            mesh.runtime_textures.remove("_DetailMask");
                        }
                    }
                }
                mesh.line_mask_png = mat.slot("_LineMask")
                    .and_then(|name| bundle.texture_png_named(name).map(orient_raw_mask))
                    .or_else(|| mesh.line_mask_png.take());
                // `OK_LINEMASK_G=1` only: the green channel is what the body line pass raises its base to, so it
                // is the one quantity on that path still unmeasured. Reported **per part** -- the body is the part
                // that matters, but filtering here would hide which part actually answered.
                if let Some(mask) = mesh.line_mask_png.as_deref() {
                    crate::material_editor::report_line_mask_green(&mesh.name, mask);
                // And the other half of that comparison: the strokes drawn into the texture itself. The mask's
                // chest is empty on both sides (`771566770`), so the reference's midline/rib arc must come from
                // here -- `OK_TEX_RELIEF=1` says how deep they are in what we hand UE, in the shoot's own unit.
                if let Some(tex) = mesh.texture_png.as_deref() {
                    crate::material_editor::report_texture_relief(&mesh.name, tex);
                    if let Ok(img) = image::load_from_memory(tex) {
                        crate::material_editor::report_uv_texel_density(
                            &mesh.name, &mesh.positions, &mesh.uvs, &mesh.indices,
                            img.width(), img.height());
                    }
                }
                }
                mesh.normal_map_png = mat.slot("_NormalMap")
                    .and_then(|name| bundle.texture_png_named(name))
                    .or_else(|| mesh.normal_map_png.take());
                // **`renderer_mat=` is the name the card's MaterialEditor entries address, and it is not
                // always the one we are about to deliver.** KK keeps two materials for the body: the *draw*
                // material that `CustomTextureControl` composites from (`ChaControl.cs:8837`, sex-dependent:
                // `cm_m_body` for male, `cf_m_body` for female) and the material on the `o_body_a` renderer.
                // The line below delivers the draw material, so on a male card the delivered name is
                // `cm_m_body` while the card's colour entries are keyed on the renderer's name -- and every
                // body colour override then misses. On a female card the two names coincide, which is why
                // this reads as correct on most cards. Printed next to the draw name so one line answers
                // "are they the same material?" without a second run. `replaced=` is whatever the mesh
                // already carried, i.e. the material this assignment **discards** -- `<none>` says the
                // renderer's own material never reached here in the first place, which is a different
                // defect from "it reached here and we overwrote it".
                crate::profile::line(format!(
                    "ok-extract: body draw mat={} shader={} replaced={} detail={} line={} normal={} \
                     shadow_extend={:?} outline_adjust={:?} linewidth={:?}",
                    mat.name, mat.shader,
                    mesh.mat.as_ref().map_or("<none>".to_owned(), |m| format!("{}|{}", m.name, m.shader)),
                    mesh.detail_mask_png.as_ref().map_or(0, Vec::len),
                    mesh.line_mask_png.as_ref().map_or(0, Vec::len),
                    // **The outline hull's width scalars, read off the material we are about to deliver.** The
                    // hull width is `_linewidthG * _OutlineAdjust * 0.001 * smoothstep(camera distance)`
                    // (`KKUTSOutlinePrograms.inl:647-666`), and `_OutlineAdjust`'s **declared default is 3.0**
                    // while the original's material carries **1.5** (B line, 2026-12-11) -- so a material that
                    // does not carry the value makes our shell twice as wide, which is the shape of the
                    // measured 1.09/0.69 px against the reference's 0.15/0.31. `None` here is therefore a
                    // reading, not a blank: it says the declared default is what the hull will use.
                    mesh.normal_map_png.as_ref().map_or(0, Vec::len), mat.float("_ShadowExtend"),
                    mat.float("_OutlineAdjust"), mat.float("_linewidthG")));
                mesh.mat = Some(mat);
            }
        }
        profile_tick("pre-skin body setup", t_mark); t_mark = Instant::now();
        let t_skin = Instant::now();
        rig_memo(rig_key("body", mesh), mesh,
            |mesh| rig_mesh(mesh, "body", body_skel.as_ref(), head_skel.as_ref(), None, None, None, None, None));
        let mut body_layers = parsed_card.as_ref().map(|card|
            me_material_copy_layers(std::slice::from_ref(mesh), &card.me_copies, outfit, "body", None)).unwrap_or_default();
        for (layer, mesh) in std::iter::once(&mut *mesh).chain(body_layers.iter_mut()).enumerate() {
        // What the composite below starts from, for the reader's live edits (crate::live_body).
        let live_base = crate::live_body::keeping().then(|| pick_named_png(&body_texs, &["cf_body_00_t"]).map(|(_, png)| png)
            .or_else(|| mesh.texture_png.clone())).flatten();
        if let Some(card)=parsed_card.as_ref() { apply_me_material_identity(mesh,card,outfit,"body",None); }
        // ChaControl writes the liquid amounts (siruLv) into the draw material; its liquid region mask and pattern come
        // with it (the body mesh's own material has none, so the skin drew no liquid). After the rig memo, which
        // returns the mesh as an earlier build made it.
        if let (Some(bundle), Some(mat)) = (skin_material_bundle.as_ref(), mesh.mat.clone()) {
            add_draw_liquid_textures(bundle, &mat, mesh, true);
        }
        profile_tick("skin+rig body", t_skin);
        check_preempted()?; // a background warm gives way to the card the user opens
        // The body's normal map converts on another thread while `compose_body_texture` and the masks/MaterialEditor
        // work below run: the card's MaterialEditor normal map when it has one (it replaces the body's below), else
        // the body's own. `mesh.normal_map_png` is final from the draw material above, and nothing between here and
        // the join touches it (checked 2026-11-27); whatever the body ends up with and was not converted here
        // converts as before, so the join's `normal_now == normal_source` guard still decides.
        //
        // It used to start after `compose_body_texture`, and then the main thread waited 39 ms per card for it
        // (`body normal convert` was 232 ms at 8 threads against 9 ms at 1: the conversion is simply longer than the
        // masks stage it was hiding behind, and the masks stage shrinks with more threads while it does not).
        // `OK_LATE_BODY_NORMAL=1` starts it at the old place instead, so one binary can run both arms.
        let start_normal_job = |mesh: &ExtractedMesh| {
            // The three arms below are **positive controls for one picture question**, not settings: on five of the
            // twelve KK cards a MaterialEditor `cf_m_body` `normalmap` override is the only thing those five share
            // (crc f7252ce2…, 2048x2048, pixel(0,0) alpha 0; `--oklib me-tex` lists them), and brown patches appear on
            // exactly those five. Whether the fault is applying the override at all, converting it, or the row flip
            // cannot be told from a byte count, so each half can be taken away on its own and shot.
            // `none`: ignore the override (the body's own map, as before the routing fix). `raw`: apply it with no
            // conversion. `noflip`: convert without the row flip. Each says so, so a shot can never be mistaken for
            // a default run.
            let (skip_me, raw) = (std::env::var_os("OK_NO_ME_BODY_NORMAL").is_some(),
                std::env::var_os("OK_ME_BODY_NORMAL_RAW").is_some());
            // What the original does to this override is settled down to the shader it blits with (kk_decomp
            // `MaterialEditorPlugin.cs:533`: `normal_convert` when alpha(0,0) is not ~1, which is these five cards)
            // and that shader is the `(1, g, b, a)` these functions already do. What is **not** readable from the
            // plugin is what its `Graphics.Blit` does to the values -- the destination is a plain `new RenderTexture`
            // whose sRGB read/write follows the project's colour space, and a gamma shift on a normal map's G/B looks
            // exactly like "wrong shading in patches". That candidate is shot with `OK_NORMAL_RAW=0`, the switch that
            // already exists; it is deliberately not a fourth arm here, because with `normal_raw()` on such an arm
            // would be byte-identical to the default (the arms test pins that down).
            let from_card = (!skip_me).then(|| parsed_card.as_ref()
                .and_then(|card| me_texture(Some(&card.me_tex), outfit, "body", None, mesh, "normalmap").map(|png| png.to_vec()))).flatten();
            // **Which normal map the body ends up with, and where it came from.** It had no line at all, so a wrong
            // one could only be described by its byte count (B 線 2026-12-04: "the same 4130457 bytes on five cards").
            // The draw material's slot name is what the original asked for; `MaterialEditor` means the card overrode it.
            let slot = mesh.mat.as_ref().and_then(|m| ["_NormalMap", "_NormalMask", "_BumpMap"].into_iter()
                .find_map(|p| m.slot(p).filter(|n| !n.is_empty()).map(|n| format!("{p}={n}")))).unwrap_or_else(|| "-".into());
            // The flip arm now names the **restored old order**, because not flipping became the default.
            let flip_restored = body_normal_flip_rows(true);
            let arm = if skip_me { " arm=OK_NO_ME_BODY_NORMAL" } else if raw { " arm=OK_ME_BODY_NORMAL_RAW" }
                else if flip_restored { " arm=OK_ME_BODY_NORMAL_NOFLIP=0 (old flip restored)" } else { "" };
            crate::profile::line(format!("ok-extract: body normal map from={} slot={slot} bytes={}{arm}",
                if from_card.is_some() { "MaterialEditor" } else { "the body's own material" },
                from_card.as_ref().or(mesh.normal_map_png.as_ref()).map_or(0, Vec::len)));
            let me_override = from_card.is_some();
            let source = from_card.or_else(|| mesh.normal_map_png.clone());
            let job = source.clone().map(|png| {
                let pack = crate::oklib::current_pack_scope();
                std::thread::spawn(move || {
                    let _pack = crate::oklib::enter_pack_scope(pack);
                    // Which arm ran, and the OUTPUT's hash. The line above this job prints the INPUT's length and
                    // names the source, which is not the same measurement: the thing that has to be comparable
                    // against the `_NormalMapForMatCap` landing (`note_normal_map` at `push.rs:415` /
                    // `accessories.rs:847`, which hashes ITS output) is what this landing finally stores. Until
                    // now only one of the two landings was instrumented, so "the same payload is treated two
                    // ways" could not be read off a log at all -- the half-installed-instrument shape.
                    // The arm name prints the arguments that actually ran (2026-12-08, ledger 264-27): it used to be
                    // the literal `rows(false,false)` while the default `OK_ME_NORMAL_SRGB` ran the `true` arm, a log
                    // line that read like this open's reading and said the opposite of it.
                    let me_srgb = crate::clothes_texture::me_override_body_source_srgb();
                    let (arm_name, src_srgb, out): (String, bool, Vec<u8>) =
                        if me_override && raw { ("me_override+raw: passthrough, NO conversion".into(), false, png) }
                        // `OK_ME_NORMAL_SRGB=1` reaches this landing too (2026-12-04): the same override also lands as
                        // `_NormalMapForMatCap`, which takes an sRGB decision in `accessories.rs`, so leaving this one
                        // out would give one run of bytes two treatments. With the switch off it is the same call as
                        // before, `source_srgb` false.
                        // `flip_rows` comes from `body_normal_flip_rows(true)`, so the default keeps the override's
                        // own rows and `OK_ME_BODY_NORMAL_NOFLIP=0` restores the old flip. The three arms stay
                        // three different outputs (RAW / old flip / default), which is what the arms gate asserts.
                        else if me_override { (format!("me_override: rows(source_srgb={me_srgb},flip={flip_restored}){}",
                                if flip_restored { ", old flip restored" } else { ", the override's own rows" }), me_srgb,
                            crate::clothes_texture::convert_runtime_normal_map_me_override(png, flip_restored)) }
                        else { ("bundle: convert_runtime_normal_map(source_srgb=false (const))".into(), false,
                            convert_runtime_normal_map(png)) };
                    crate::profile::line(format!("ok-extract: body normal map OUT arm={arm_name}"));
                    crate::clothes_texture::note_normal_map("body", "_NormalMap", &out, src_srgb);
                    out
                })
            });
            (source, job)
        };
        let start_late = std::env::var_os("OK_LATE_BODY_NORMAL").is_some();
        let (mut normal_source, mut normal_job) = if start_late { (None, None) } else { start_normal_job(mesh) };
        let t_body_tex = Instant::now();
        let body_paint = parsed_card.as_ref().and_then(|card| crate::body_paint::resolve(game_root,
            &vanilla, &mod_catalog, card, &guid_index, skin_material_bundle.as_deref()));
        compose_body_texture(
            mesh,
            parsed_card.as_ref(),
            skin_tint,
            skin_sub,
            &body_texs,
            outfit,
            body_sex,
            body_paint.as_ref(),
        );
        // ChaControl.ChangeSettingBodyDetail assigns the list's normal and
        // line detail to the draw material, then sets DetailNormalMapScale.
        // main_skin combines this detail normal with cf_m_body's base normal;
        // the Koikano and Shader Forge DXBC use different blend operators.
        let mut body_normal_detail_png = None;
        if let Some(card) = parsed_card.as_ref() {
            if let Some(mat) = mesh.mat.as_mut() {
                mat.floats.insert("_DetailNormalMapScale".into(), card.body_detail_power);
                // VisibleAddBodyLine overwrites the draw material after it is
                // loaded; mm_base's serialized default is always on.
                // **Scope: the body, and only the body.** This sits inside `body_mesh`'s block (opened at the
                // `if let Some(mesh) = body_mesh.as_mut()` above), so the face's own KKUTS material keeps its
                // `_linetexon` -- and it must: the face is the one non-body part that both carries this
                // parameter and actually draws with it (24 px on c12's head, B line 2026-12-11), so a "fix"
                // generalised to the KKUTS *family* would delete those. ForgeHair/ForgeOpaque do not declare
                // the parameter at all, and every non-body part already drew 0-2 px (flicker at one point,
                // not a line) before this change.
                // **The write that used to be here is gone, and the reason is the acceptance that failed.**
                // It wrote `_linetexon = 0`, and the card reader then measured every body MID at 1: the
                // parameter's declared default *is* 1, so an absent key leaves the pass on, and a 0 written here
                // is overwritten by any later writer (`session.rs`'s `mesh.mat.float`). What the original has is
                // not a 0 -- it is **no mask**, and the pass multiplies by the mask's `black` default. So the cut
                // moved to `strip_body_render_line_inputs`, called below once the mask has finished loading
                // (`:963` assigns it after this block, so stripping here would strip nothing).
                let _ = &card.body_draw_add_line;
                // **Said, because it is the discriminator for (丙)7 and nothing printed it.** The reference has a
                // fine dark contour under the breast and in the cleavage; we have none, and `main_skin` declares
                // exactly one line pass: `_LineMask` (`deftex=black`) gated by `_linetexon` (declared default 1).
                // Measured 2026-12-11: `_ShadowColor` is **not** the cause (the shoot restored it with
                // `EnableShadows=True` and the line still did not appear; its declared value is neutral grey
                // 0.628³, which darkens areas rather than drawing a line). So the first thing to know is whether
                // we hand the pass a 0 while the original hands it a 1 -- one value, and no dump can say it
                // (`dump_outfit_audit.rs:122-126` prints `_ShadowColor`/`_LineColor`/`_DetailNormalMapScale`, not
                // this). Same shape as the arms report: one line per distinct value, both ways, so the shoot can
                // read it back from the reader's own log instead of trusting the card. **Not** through
                // `announce_arm`: the shoot reports everything matching `OK arm OK_...=` as an arm that ran, and
                // this is a card value, not a switch -- saying it that way would claim an arm is on.
                // **`stage=as_written_here`, and that is not the delivered value.** The delivered one is read far
                // later, at `session.rs`'s `mesh.mat.float("_linetexon")`, so any writer in between wins over this
                // line: the card's ME floats (no whitelist) and the XML defaults of a shader switch both can.
                // 2026-12-11: c09 self-reported 1 here while the shoot read 0 off the live MID -- so this line
                // answers "what did we compute", never "what did the material get". `profile::late_write` says
                // when a later writer replaced it (`LATE_WRITE_KEYS`).
                crate::profile::say_once(format!(
                    "ok-extract: body line pass stage=as_written_here written=nothing \
                     (card.body_draw_add_line={}; the flag keeps its declared 1, as the original's renderer \
                     material does, and the mask is taken off below)",
                    card.body_draw_add_line));
                let _ = &mat;
            }
            if let Some(line) = load_catalog_png(
                game_root, &vanilla, &mod_catalog, Some(card), &guid_index, 420, card.body_detail_id,
                "LineMask", &head_texs, &body_texs,
            ) {
                mesh.line_mask_png = Some(orient_raw_mask(line));
            }
            if let Some(detail) = load_catalog_png(
                game_root, &vanilla, &mod_catalog, Some(card), &guid_index, 420, card.body_detail_id,
                "NormallMapDetail", &head_texs, &body_texs,
            ) {
                // `stage=card_value`: this is the card's `detailPower`, not the material's final
                // value -- three more writers run after this block, so a reading taken here cannot
                // be set against the original's material-final number (2026-12-04 one was, and the
                // "two sides differ" that came out of it was never measured). The final value
                // prints as `stage=as_delivered` at the consumer, in `session::from_mesh`.
                eprintln!("ok-extract: body normal detail stage=card_value id={} scale={:.3} bytes={}",
                    card.body_detail_id, card.body_detail_power, detail.len());
                // Koikano/main_skin samples _NormalMap and _NormalMapDetail
                // independently (0072.asm.txt t7/t8). Keep the detail map
                // separate; pre-blending it changes the sampled normal.
                body_normal_detail_png = Some(convert_runtime_normal_map(detail));
            } else {
                // The scale belongs on both branches. `_DetailNormalMapScale` is written
                // unconditionally at the top of this block, so printing it only where the texture
                // resolved means the one number you need when the abs are missing -- the strength
                // the detail normal is applied at -- is absent from exactly the cards that are
                // missing them. A strength that never got applied and a texture that is not there
                // look the same on screen. (2026-12-04, c10/c03 abs.)
                // Same stage name for the same reason: `scale=` here is the card's value with three
                // writers still to come, and it looks exactly like a final one.
                eprintln!("ok-extract: body normal detail unavailable stage=card_value id={} scale={:.3}",
                    card.body_detail_id, card.body_detail_power);
            }
        }
        profile_tick("compose_body_texture", t_body_tex);
        check_preempted()?; // a background warm gives way to the card the user opens
        eprintln!(
            "ok-extract: body tex {} bytes name={}",
            mesh.texture_png.as_ref().map(|p| p.len()).unwrap_or(0),
            mesh.texture_name
        );
        // ChaControl assigns the equipped top/inner's _AlphaMask to the draw
        // material. Keep it separate from MainTex: main_skin samples t0 at
        // the body's UV and clips min(max(r,1-alpha_a),max(g,1-alpha_b)).
        t_mark = Instant::now();
        if start_late { let (s, j) = start_normal_job(mesh); normal_source = s; normal_job = j; }
        let mut body_blend = "opaque";
        if let Some(card) = parsed_card.as_ref() {
            mesh.alpha_mask_png = over_body_mask_png(game_root, card, &vanilla, &mod_catalog, &guid_index, outfit)
                .map(orient_raw_mask);
            if mesh.alpha_mask_png.is_some() {
                eprintln!("ok-extract: body over-mask loaded");
            }
        }
        // KSOX `BodyOver` overlay (type 1), applied after the alpha mask.
        if let Some(card) = parsed_card.as_ref() {
            if let Some(ov) = ksox_overlay_png(card, outfit, 1) {
                if let Some(png) = mesh.texture_png.as_ref() {
                    if let Some(c) = composite_overlay(png, &ov) {
                        mesh.texture_png = Some(c);
                        eprintln!("ok-extract: body over-overlay applied");
                    }
                }
            }
        }
        let live_drawn = live_base.is_some().then(|| mesh.texture_png.clone()).flatten();
        let (mut live_fixed, mut live_detail_fixed, mut live_mask) = (false, false, None);
        // Material Editor applies material texture overrides after ChaControl
        // creates the draw material. Body bypasses the generic clothing/hair
        // path, so apply the same renderer/material lookup explicitly here.
        if let Some(card) = parsed_card.as_ref() {
            // Body bypasses push_meshes. Replay its texture-coordinate edits
            // before emit_part captures the material ST fields. Keep this
            // addition confined to texture transforms, not unrelated numeric
            // shader properties that this legacy body path does not yet port.
            let transforms:crate::card::MeFloatMap=card.me_float.iter()
                .filter(|((_,_,_,_,property),_)|["_st_x","_st_y","_st_z","_st_w"].iter()
                    .any(|axis|property.to_ascii_lowercase().ends_with(axis)))
                .map(|(key,value)|(key.clone(),*value)).collect();
            apply_me_floats(&transforms,outfit,"body",None,mesh);
            if let Some(png) = me_maintex(Some(&card.me_tex), outfit, "body", None, mesh) {
                eprintln!("ok-extract: ME body MainTex bytes={}", png.len());
                live_fixed = true;
                mesh.texture_png = Some(png.to_vec());
                mark_material_editor_main_texture(mesh);
            }
            const ME_BODY_SLOTS: [(&str, u8); 4] = [
                ("detailmask", 0u8), ("linemask", 1), ("normalmap", 2), ("alphamask", 3),
            ];
            // **The denominator for every "this card overrides no body texture" reading.** Until now
            // the loop below printed a line only on a hit, so "the card overrides nothing" and "this
            // path never ran" printed the same nothing -- B line found **0** of those lines across 159
            // reader logs, and that zero cannot tell the two apart (2026-12-04). So both halves go out
            // on one line: the slots we ask for, and the body properties the card actually holds. A
            // property the card carries that is not in our list is then visible instead of being
            // invisible by construction, which is how `_NormalMapDetail` stayed invisible: the head's
            // list (`head_body.rs`) has it, this one does not.
            {
                // Exactly the body's own draw material, not "anything whose name contains body": the
                // first version of this line matched `cf_m_bodytights.*` as well, which is a garment,
                // and on c12 that turned 3 body properties into a list of 27. A substring is the same
                // mistake as a grep for a word two messages share.
                let is_body_mat = |o: &str| {
                    let o = o.to_ascii_lowercase();
                    o == "cf_m_body" || o == "cm_m_body"
                };
                let mut held: Vec<String> = card.me_tex.keys()
                    .filter(|k| is_body_mat(&k.3)).map(|k| k.4.to_ascii_lowercase()).collect();
                held.sort();
                held.dedup();
                let dropped: Vec<&String> = held.iter()
                    .filter(|p| !ME_BODY_SLOTS.iter().any(|(s, _)| *s == p.as_str())).collect();
                let others = card.me_tex.keys()
                    .filter(|k| !is_body_mat(&k.3) && k.3.to_ascii_lowercase().contains("body")).count();
                eprintln!("ok-extract: ME body slots asked={:?} card_holds={}/{:?} not_asked_for={}/{:?} \
                    other_body_named_objects={others}",
                    ME_BODY_SLOTS.map(|(s, _)| s), held.len(), held, dropped.len(), dropped);
            }
            for (slot, setter) in ME_BODY_SLOTS {
                if let Some(png) = me_texture(Some(&card.me_tex), outfit, "body", None, mesh, slot) {
                    eprintln!("ok-extract: ME body {slot} bytes={}", png.len());
                    match setter {
                        0 => {
                            if crate::live_body::keeping() {
                                let settings = mesh.runtime_textures.get("_DetailMask").copied().unwrap_or([1, 0, 0, 0, 0]);
                                live_mask = mesh.detail_mask_png.clone().map(|png| std::sync::Arc::new(crate::live_body::Over { png, settings }));
                            }
                            apply_me_body_detail_mask(mesh, png.to_vec())
                        }
                        1 => mesh.line_mask_png = Some(png.to_vec()),
                        // `OK_NO_ME_BODY_NORMAL` takes the override away here too, or the body would get it back
                        // after `start_normal_job` left it out and the conversion arm would be shot by mistake.
                        2 if std::env::var_os("OK_NO_ME_BODY_NORMAL").is_none() => mesh.normal_map_png = Some(png.to_vec()),
                        2 => {},
                        _ => mesh.alpha_mask_png = Some(png.to_vec()),
                    }
                }
            }
            // **`_NormalMapDetail` from the card.** The slot list above has four entries and this is
            // not one of them, so until 2026-12-04 a card's own detail normal for the body was read by
            // nothing at all -- measured on **9 of the 12** KK cards (c01-c06, c10-c12; c09 holds seven
            // other body properties but not this one, c07/c08 hold none). The channel was already
            // wired end to end (`body_normal_detail_png` -> `part.normal_detail` and the part's
            // `_NormalMapDetail` shader texture): what was missing is only the override.
            //
            // The conversion is the **override's**, not the bundle's. `start_normal_job` settles this
            // for the body's `_NormalMap`: a MaterialEditor override takes
            // `convert_runtime_normal_map_me_override(png, body_normal_flip_rows(true))` while a
            // bundle texture takes `convert_runtime_normal_map`. Those are two different outputs (the
            // row order, since `cf10e0390`, and the sRGB reach), and this landing is the same kind of
            // source as that one, so it must take the same branch -- using the bundle converter here
            // would be the `override`-vs-`bundle` boundary crossed on one of its two properties.
            //
            // `OK_NO_ME_BODY_NORMAL_DETAIL=1` takes the override away again: the negative control for
            // the picture question, and the arm that shows this landing is reached at all.
            if std::env::var_os("OK_NO_ME_BODY_NORMAL_DETAIL").is_none() {
                if let Some(png) = me_texture(Some(&card.me_tex), outfit, "body", None, mesh, "normalmapdetail") {
                    let flip_restored = body_normal_flip_rows(true);
                    live_detail_fixed = true;
                    // The values the shader must read; encoded for the sRGB slot where the record is written below
                    // (2026-12-09, ledger 264-87/88/90).
                    body_normal_detail_png = Some(
                        crate::clothes_texture::convert_runtime_normal_map_me_override(png.to_vec(), flip_restored));
                    // **The source label gate asks for this line.** "The catalogue happened to give a
                    // detail normal too" and "the card's own override is in that slot" are not the
                    // same answer, and a byte count cannot tell them apart.
                    crate::profile::line(format!("ok-extract: body normal detail from=MaterialEditor \
                        bytes={} flip_restored={flip_restored}",
                        body_normal_detail_png.as_ref().map_or(0, Vec::len)));
                }
            }
        }
        if let Some(mask) = mesh.alpha_mask_png.take() {
            mesh.alpha_mask_png = body_mask_for_alpha_state(&mask, clothes_alpha_state(manifest.clothes_states[0]));
            if mesh.alpha_mask_png.is_some() { body_blend = "masked"; }
        }
        profile_tick("body masks+ME", t_mark); t_mark = Instant::now();
        let normal_now = mesh.normal_map_png.take();
        let converted = match normal_job {
            Some(job) if normal_now.is_some() && normal_now == normal_source => job.join().ok(),
            Some(job) => { let _ = job.join(); None }
            None => None,
        };
        mesh.normal_map_png = converted.or_else(|| normal_now.map(convert_runtime_normal_map));
        profile_tick("body normal convert", t_mark); t_mark = Instant::now();
        // **The bytes the body actually ends up with**, so "this switch changed the picture" can be told from "this
        // switch changed the body". `OK_NORMAL_RAW` only ever gates `source_srgb`, and the body's conversion passes
        // `source_srgb = false`, so it cannot change this hash -- but that is a claim about code, and a hash is a
        // measurement (B 線 2026-12-04 saw the torso change under `OK_NORMAL_RAW=0` and could not tell which
        // texture moved).
        crate::profile::line(format!("ok-extract: body normal map stored bytes={} fnv={:016x}",
            mesh.normal_map_png.as_ref().map_or(0, Vec::len),
            mesh.normal_map_png.as_ref().map_or(0, |p| p.iter().fold(0xcbf2_9ce4_8422_2325u64,
                |h, b| (h ^ u64::from(*b)).wrapping_mul(0x1000_0000_01b3)))));
        if let Some(card)=parsed_card.as_ref() {apply_native_skin_draw_settings(game_root,mesh,card,outfit,true);}
        if let Some(s) = mesh.mat.as_ref().map(|m| m.shader.to_ascii_lowercase()) {
            if matches!(s.as_str(), "kkutsalpha" | "kkutsalpha_tess" | "kkussalpha") { body_blend = "translucent"; }
            else if matches!(s.as_str(), "kkuts" | "kkuts_tess" | "kkuss") { body_blend = "masked"; }
        }
        // Mods' texture post-processing (material.post_texture) on her skin, as push.rs does for the other parts.
        crate::mod_forward::post_texture("body", &mesh.name, outfit, &mut mesh.texture_png);
        // The encoded bytes and their sRGB record, together and under one condition: the same as the
        // `_NormalMapDetail` insertion below, after the draw settings above may have switched the shader. The record
        // is written, not left to the UE call site's default (a missing record inherits whichever default that call
        // site has). Both sources go through it: the ME override (264-89) and the catalogue's bundle normal, whose
        // raw bytes in this sRGB slot gave c09 the same y −0.553 tilt and D1 −27.9 (264-90).
        if body_normal_detail_png.is_some()
            && mesh.mat.as_ref().is_some_and(|m| crate::is_kkuss_shader(&m.shader) || crate::is_kkuts_shader(&m.shader)) {
            body_normal_detail_png = body_normal_detail_png.map(crate::clothes_texture::body_detail_normal_for_srgb_slot);
            crate::clothes_texture::mark_native_runtime_normal_texture(mesh, "_NormalMapDetail");
        }
        // **The line pass comes off the body's render material here**, after every writer that could put the mask
        // back (`:963` loads it from category 420, and an uncensor replacement inherits the body's at `:629`).
        // The original gives this material neither half of that pass -- both go to the composite -- so we drew
        // strokes it does not: 136 px on c01's torso and 1,157 px on c12's, whose body includes the hands.
        crate::head_body::strip_body_render_line_inputs(mesh);
        crate::profile::line(format!(
            "ok-extract: body line pass stage=as_delivered line_mask={} _linetexon={:?} \
             (both absent is the original's state)",
            if mesh.line_mask_png.is_some() { "present" } else { "absent" },
            mesh.mat.as_ref().and_then(|m| m.floats.get("_linetexon"))));
        let stem = if layer==0 { "body".into() } else { format!("body_material_layer_{layer}") };
        let (p, tex) = emit_part(out_dir, &mut session_parts, &stem, "body", mesh, body_blend, false)?;
        if let (true, Some(part)) = (crate::live_body::keeping(), session_parts.len().checked_sub(1)) {
            use crate::live_body::{Inputs, Left, Recipe, Texture};
            let texture = match live_base {
                // The part draws these very bytes: nothing (a mod's post-processing) came after them.
                Some(base) if live_drawn.is_some() && (live_fixed || session_parts[part].png == live_drawn) => {
                    let card = parsed_card.as_ref();
                    let recipe = std::sync::Arc::new(Recipe::new(Inputs { base,
                        mask: pick_named_png(&body_texs, &[if body_sex == 0 { "cm_body_00_mc" } else { "cf_body_00_mc" }]).map(|(_, png)| png),
                        under: card.and_then(|c| ksox_overlay_png(c, outfit, 3)), over: card.and_then(|c| ksox_overlay_png(c, outfit, 1)),
                        painted: true, paint: body_paint }));
                    if live_fixed { Texture::Covered(Some(recipe)) } else { Texture::Composited(recipe) }
                }
                _ if live_fixed => Texture::Covered(None),
                _ => Texture::Unknown,
            };
            // As `body_normal_detail_png` is delivered above: recorded and encoded where the shader reads it so.
            let encoded = mesh.mat.as_ref().is_some_and(|m| crate::is_kkuss_shader(&m.shader) || crate::is_kkuts_shader(&m.shader));
            let wrap = crate::clothes_texture::runtime_texture_wrap(mesh, "_NormalMapDetail");
            let detail = (!live_detail_fixed).then_some((if encoded { [1, wrap, wrap, 1, 1] } else { [1, wrap, wrap, 0, 0] }, encoded));
            live_skin.push(Left { part, texture, skin: Some(crate::live_body::Skin { detail, mask: live_mask }) });
        }
        crate::material_editor::apply_me_shadow_color(parsed_card.as_ref(), outfit, "body", mesh, &mut session_parts);
        crate::material_editor::report_skin_shade("body", mesh);
        profile_tick("body draw+emit", t_mark); t_mark = Instant::now();
        check_preempted()?; // a background warm gives way to the card the user opens
        if let Some(part) = session_parts.last_mut() {
            // **One field, one crossing, and UE binds it under the name a shader samples.** Until
            // `952ba2471` the dedicated field was all there was, and UE bound it as `_NormalDetail`, a
            // name **no binding table declares**, so the body's detail normal reached no shader at all
            // (82 of 101 OK cards). That was patched here by *also* inserting the bytes into
            // `part.shader_textures["_NormalMapDetail"]` with a sampler record -- the slot every skin
            // recipe does sample -- which fixed the picture and left the same bytes crossing twice, the
            // second copy decoded and mipped by UE for a dead name.
            //
            // The terminal state is the other side: `KKRuntimeMaterial.cpp` now binds this field as
            // `_NormalMapDetail`, so the duplicate is gone from here. The triple UE ends up with is
            // unchanged, by construction and by measurement: that record was `[1,wrap,wrap,0,0]` =
            // `filter=1 wrap=0,0 srgb=0 mip_policy=0` on **all 3432** body landings of the 101 OK cards
            // (`OKTEXSET-WRITE at=extract.rs`, one writer, one tuple), and the struct defaults
            // (`KKRuntimeMaterial.h`: `Filter=1,WrapU=0,WrapV=0,EncodedMips=false`) plus `Linear=true`
            // (`S.SRGB=!Linear`) plus the `tex_wraps` read at `:291` -- the same source `runtime_texture_wrap`
            // drew from -- reproduce it with no record at all. Removing the record too is what keeps
            // `record_without_bytes` empty: a record for bytes that no longer travel in that map is the
            // half-written pair of `9af22bc0d` pointing the other way.
            //
            // **No shader test here, and none below.** KK `ChaControl.cs:4892` / KKS `:4807` set this slot
            // unconditionally (`ChangeTexture` is plain `mat.SetTexture`) and let Unity drop the call where
            // the shader declares no such property; UE ignores an unbound parameter the same way. Asking
            // the material's own declaration was tried and does not work: `tex_slots` keeps only the
            // `m_TexEnvs` entries whose texture resolved (`unity.rs:4026`), and this property is unassigned
            // in the authored material **because** the original assigns it at runtime -- 0 of 4242 body
            // landings admitted. Do not reintroduce either gate.
            part.normal_detail = body_normal_detail_png;
        }
        if let (Some(card), Some(part)) = (parsed_card.as_ref(), session_parts.last_mut()) {
            // ChaControl.ChangeSettingNip / ChangeSettingUnderhair assign these
            // to the draw material after CreateBodyTexture. They use separate
            // authored UV channels and must not be baked into its MainTex.
            // `load_catalog_display_texture` asks the catalogue by id and never looks at the card's KKEx resolves, so
            // a nipple texture from a mod this installation lacks used to come out as the same-numbered vanilla one,
            // while the original has 99999999 in that field and a null texture.
            //
            // **The project already ruled on this shape**: an id whose mod is missing does not get a same-numbered
            // stand-in, because the number is a collision and not the thing (`69d6bb886` and the cross-category cut
            // at `push.rs`'s `lookup_entry`). This is the same rule reaching a texture id. The decision rests on two
            // measured things, not on a picture: the original's field holds `99999999` (`UniversalAutoResolver`'s
            // three branches, replayed by `texture_id_taken_off`), and `nipId` is a registered property
            // (`StructReference.cs:104`, category 423). `OK_NIP_SAME_NUMBER=1` restores the stand-in for an A/B.
            crate::face_texture::note_registered_texture_ids(&vanilla, &mod_catalog, card, &guid_index);
            let nip_taken_off = crate::face_texture::texture_id_taken_off(&vanilla, &mod_catalog, card, &guid_index,
                423, card.nip_id, None);
            let keep_stand_in = std::env::var("OK_NIP_SAME_NUMBER").as_deref() == Ok("1");
            if nip_taken_off {
                eprintln!("ok-extract: body nip id={}: the mod is not installed, so the original has 99999999 here \
                    and its texture is null; {}", card.nip_id,
                    if keep_stand_in { "OK_NIP_SAME_NUMBER=1: keeping the same-numbered catalogue row" }
                    else { "we draw none either" });
            }
            if let Some((png, settings)) = (!nip_taken_off || keep_stand_in).then(|| load_catalog_display_texture(
                game_root, &vanilla, &mod_catalog, Some(card), &guid_index, 423, card.nip_id, "NipTex",
            )).flatten() {
                part.overtex_png = Some(png);
                assign_display_texture_settings(part, "_overtex1", settings);
            }
            part.overcolor = mesh.mat.as_ref().and_then(|m| m.color("_overcolor1")).unwrap_or(card.nip_color);
            part.nip_size = mesh.mat.as_ref().and_then(|m| m.float("_nipsize")).unwrap_or(card.areola_size);
            part.nip_specular = mesh.mat.as_ref().and_then(|m| m.float("_nip_specular")).unwrap_or(card.nip_gloss_power);
            if card.underhair_id != 0 {
                if let Some((png, settings)) = load_catalog_display_texture(
                    game_root, &vanilla, &mod_catalog, Some(card), &guid_index, 424, card.underhair_id, "UnderhairTex",
                ) {
                    part.overtex2_png = Some(png);
                    assign_display_texture_settings(part, "_overtex2", settings);
                }
                part.overcolor2 = mesh.mat.as_ref().and_then(|m| m.color("_overcolor2")).unwrap_or(card.underhair_color);
            }
            // The ids as well as the byte counts: with only the bytes, "the card asks for no
            // underhair" and "the card asks for one and the lookup found nothing" print the same
            // `underhair=0`, so the question cannot be asked of this line at all. (2026-12-04,
            // chasing c10's missing pubic hair -- the original draws it, we do not.)
            eprintln!("ok-extract: body display overtex nip={} (nipId={}) underhair={} (underhairId={}) \
                uv1={} uv2={} color={}",
                part.overtex_png.as_ref().map_or(0, Vec::len), card.nip_id,
                part.overtex2_png.as_ref().map_or(0, Vec::len), card.underhair_id,
                part.uv2.len(), part.uv3.len(), part.vertex_colors.len());
        }
        // Every layer the body ends up with, hashed: the inventory the mottle hunt needs before any more arms
        // (`clothes_texture::note_part_textures` says why).
        if let Some(part) = session_parts.last() { crate::clothes_texture::note_part_textures(part); }
        seen_meshes.insert(mesh.name.to_ascii_lowercase());
        parts.push(ManifestPart {
            role: "body".into(),
            path: p,
            guid: None,
            mesh: mesh.name.clone(),
            texture: tex,
            blend: body_blend.into(),
            ..Default::default()
        });
        }
    }
    // Penis and scrotum are separate body renderers. A replacement body that
    // does not ship them keeps the penis inside o_body_a; do not also attach
    // the vanilla meshes to that rig. The gallery hides these until asked.
    let mut genital_emitted = 0;
    // Parts keep the order the sources list them (a HashMap here gave a different part order on every run).
    let mut genital_best: Vec<ExtractedMesh> = Vec::new();
    for mesh in genital_sources {
        if mesh.positions.is_empty() || !is_genital_display_mesh(&mesh.name) { continue; }
        match genital_best.iter_mut().find(|prev| prev.name.eq_ignore_ascii_case(&mesh.name)) {
            Some(prev) => { if prev.positions.len() < mesh.positions.len() { *prev = mesh; } }
            None => genital_best.push(mesh),
        }
    }
    for mut mesh in genital_best {
        if !seen_meshes.insert(mesh.name.to_ascii_lowercase()) { continue; }
        rig_memo(rig_key("genital", &mesh), &mut mesh, |mesh| {
            let part_skel = mesh.smr_skel.clone();
            mesh.skel_kind = 1;
            if let (Some(sk), Some(ps)) = (body_skel.as_ref(), part_skel.as_ref()) {
                remap_part_to_body(mesh, sk, ps);
                let _ = skin_mesh(mesh, sk);
            } else if let Some(sk) = body_skel.as_ref() {
                let _ = skin_mesh(mesh, sk);
            }
        });
        let stem = format!("genital_{}", mesh.name.replace(['/', '\\'], "_"));
        let (p, tex) = emit_part(out_dir, &mut session_parts, &stem, "body", &mesh, "opaque", false)?;
        if let (true, Some(card), Some(part)) = (crate::live_body::keeping(), parsed_card.as_ref(), session_parts.len().checked_sub(1)) {
            use crate::live_body::{Left, Recipe, Texture};
            let texture = crate::head_body::uncensor_genital_inputs(game_root, card, &mesh)
                .map_or(Texture::Unknown, |inputs| Texture::Composited(std::sync::Arc::new(Recipe::new(inputs))));
            live_skin.push(Left { part, texture, skin: None });
        }
        eprintln!("ok-extract: genital mesh {} verts={} tex={}",
            mesh.name, mesh.positions.len(), mesh.texture_png.as_ref().map_or(0, Vec::len));
        genital_emitted += 1;
        parts.push(ManifestPart {
            role: "body".into(),
            path: p,
            guid: None,
            mesh: mesh.name.clone(),
            texture: tex,
            blend: "opaque".into(),
            ..Default::default()
        });
    }
    if genital_emitted == 0 && parsed_card.as_ref().is_some_and(|card| card.sex == 0) {
        eprintln!("ok-extract: no separate penis or scrotum mesh; the display toggle has nothing to switch");
    }
    // NOTE: the mouth (o_mnpa/o_mnpb) is a face child whose SMR has its own
    // bone list and a runtime pattern atlas (cf_t_mnpb_00_XX); it needs the
    // mouth SMR skeleton + cf_m_face composite, not the body skeleton.
    // Mouth (lips): o_mnpa/o_mnpb have their own SMR bone list; rig with that
    // skeleton and use the cf_t_mnpb_00_XX pattern atlas.
    for mname in ["o_mnpb", "o_mnpa"] {
        let Some(mut mesh) = body_meshes
            .iter()
            .filter(|m| m.name.eq_ignore_ascii_case(mname))
            .max_by_key(|m| m.positions.len())
            .cloned()
        else {
            continue;
        };
        if !seen_meshes.insert(mesh.name.to_ascii_lowercase()) {
            continue;
        }
        // o_mnpa / o_mnpb are hidden by the card preview (StudioEditor hides
        // them too); they are not the mouth.
        if is_hidden_part(&mesh.name) {
            continue;
        }
        rig_memo(rig_key("mouth", &mesh), &mut mesh, |mesh| {
            let part_skel = crate::unity::skeleton_for_mesh(&body_bundle, &mesh.name);
            rig_mesh(
                mesh,
                "mouth",
                body_skel.as_ref(),
                head_skel.as_ref(),
                None,
                part_skel.as_ref(),
                None,
                None,
                None,
            );
        });
        if std::env::var("OK_FACE_RAW").is_ok() {
            for i in 0..4 {
                let n = format!("cf_t_mnpb_00_{i:02}");
                if let Some((_, png)) = crate::unity::named_png_from_bundle(
                    &game_root.join("abdata/chara/etc.unity3d"),
                    &[&n],
                ) {
                    let _ = std::fs::write(
                        crate::dump_path(&format!("mnpb_{i:02}.png")),
                        &png,
                    );
                }
            }
        }
        if let Some((_, png)) = crate::unity::named_png_from_bundle(
            &game_root.join("abdata/chara/etc.unity3d"),
            &["cf_t_mnpb_00_00"],
        ) {
            mesh.texture_png = Some(png);
        }
        let stem = format!("mouth_{}", sanitize(&mesh.name));
        let (p, tex) = emit_part(out_dir, &mut session_parts, &stem, "mouth", &mesh, "masked", false)?;
        parts.push(ManifestPart {
            role: "mouth".into(),
            path: p,
            mesh: mesh.name.clone(),
            texture: tex,
            blend: "masked".into(),
            ..Default::default()
        });
    }
    if std::env::var("OK_FACE_RAW").is_ok() {
        for m in head_meshes.iter() {
            if m.name.to_ascii_lowercase().contains("face") {
                eprintln!(
                    "ok-extract: HEADFACE {} path={} sub={} v={} tris={} material={:?} shader={:?}",
                    m.name,
                    m.path_id,
                    m.submesh_index,
                    m.positions.len(),
                    m.indices.len() / 3,
                    m.mat.as_ref().map(|x| x.name.as_str()),
                    m.mat.as_ref().map(|x| x.shader.as_str())
                );
            }
        }
    }
    // ChaControl loads the head prefab and draws the renderer named `cf_O_face`.
    // `p_cf_head_bone.source_mesh` is 0 (different bundle), so matching by path
    // id, or falling back to the largest mesh, bound the face texture to
    // `cf_O_eyeline` and never emitted the face. KK_091207's session had no
    // `cf_O_face`; the editor drew that eyeline opaque.
    let face_mesh = crate::unity::pick_face(&head_meshes).cloned().or_else(|| {
        eprintln!(
            "ok-extract: cf_O_face missing from head prefab '{head_main}', using vanilla p_cf_head_00"
        );
        let vb = crate::gamefs::read_source(&vanilla_head_bundle).unwrap_or_default();
        if vb.is_empty() {
            return None;
        }
        let parsed = crate::unity::parse_bundle_cached(vb);
        let (ms, _) = parsed.meshes_for_maindata("p_cf_head_00");
        crate::unity::pick_face(&ms).cloned()
    });
    // The body's own material values, next to the face's below: the head and the body are shaded from different
    // materials, so when a head looks warmer or paler than everything below the neck this is the first pair of
    // lines to compare (2026-11-30).
    if let Some(mat) = body_mesh.as_ref().and_then(|m| m.mat.as_ref()) {
        eprintln!("ok-extract: body material={} shader={} rimV={:?} rimPower={:?} shadowColor={:?}",
            mat.name, mat.shader, mat.float("_rimV"), mat.float("_rimpower"), mat.color("_ShadowColor"));
    }
    let face_mesh=face_mesh.filter(|_| std::env::var("OK_SKIP_FACE").is_err());
    let mut face_layers=Vec::new();
    let mut detail_layers=Vec::new();
    if let Some(card)=parsed_card.as_ref() {
        let mut skin_names=std::collections::HashSet::new();
        if let Some(material)=face_mesh.as_ref().and_then(|mesh|mesh.mat.as_ref()) {
            skin_names.insert(crate::card::me_mat_key(&material.name));
        }
        if let Some(face)=&face_mesh {
            skin_names.extend(crate::material_editor::me_face_mat_names(&face.name));
        }
        for copy in card.me_copies.iter().filter(|copy|copy.object_type==4&&copy.slot==0) {
            if skin_names.contains(&copy.source) { skin_names.insert(crate::card::me_mat_key(&copy.copy)); }
        }
        for layer in me_material_copy_layers(&head_meshes,&card.me_copies,outfit,"head",None) {
            if let Some(face)=face_mesh.as_ref().filter(|face|face.path_id==layer.path_id && face.renderer_names==layer.renderer_names) {
                if layer.mat.as_ref().is_some_and(|material|skin_names.contains(&crate::card::me_mat_key(&material.name))) {
                    let mut mesh=face.clone();
                    mesh.mat.as_mut().unwrap().name.clone_from(&layer.mat.as_ref().unwrap().name);
                    mesh.indices=layer.indices;
                    mesh.submesh_index=layer.submesh_index;
                    face_layers.push(mesh);
                    continue;
                }
            }
            detail_layers.push(layer);
        }
    }
    // ChaControl.ChangeSettingFaceDetail: the list's line mask and its detail normal, or none of either, on the draw
    // material. Its red draws lines (KK_382912's strokes under the eyes: 738 pixels of the original's face, none of ours
    // before 2026-12-23); its blue, the shade under the chin, moves next to nothing in the original in any light tried.
    let face_detail: Option<[Option<Vec<u8>>; 2]> = parsed_card.as_ref().filter(|_| std::env::var_os("OK_NO_FACE_DETAIL").is_none()).map(|card| {
        let read = |key: &str| load_catalog_png(game_root, &vanilla, &mod_catalog, Some(card), &guid_index, 400, card.detail_id, key, &[], &[]);
        crate::okstrict::late(|| [read("LineMask").map(orient_raw_mask), read("NormallMapDetail").map(convert_runtime_normal_map)])
    });
    for (layer, mut mesh) in face_mesh.into_iter().chain(face_layers).enumerate() {
        if let Some(card)=parsed_card.as_ref() { apply_me_material_identity(&mut mesh,card,outfit,"head",None); }
        if let Some(mat) = mesh.mat.as_ref() {
            eprintln!("ok-extract: face material={} shader={} rimV={:?} rimPower={:?} faceNormal={:?} shadowColor={:?}",
                mat.name, mat.shader, mat.float("_rimV"), mat.float("_rimpower"),
                mat.float("_FaceNormalG"), mat.color("_ShadowColor"));
        }
        eprintln!(
            "ok-extract: face mesh={} verts={} prefab={head_main}",
            mesh.name,
            mesh.positions.len()
        );
        // Diagnostic `OK_FACE_DROP_CAVITY`: drop `cf_O_face` triangles whose
        // vertices all sample the vanilla `cf_face_00_t` mouth-cavity rectangle
        // (a dark patch otherwise shows on the chin).
        if std::env::var("OK_FACE_DROP_CAVITY").is_ok() {
            let mut kept = Vec::with_capacity(mesh.indices.len());
            let mut dropped = 0usize;
            for t in mesh.indices.chunks_exact(3) {
                let all = t.iter().all(|&v| {
                    let q = mesh.uvs.get(v as usize).copied().unwrap_or([0.0, 2.0]);
                    (0.28..=0.72).contains(&q[0])
                        && ((0.78..=1.0).contains(&q[1]) || (0.005..=0.23).contains(&q[1]))
                });
                if all {
                    dropped += 1;
                } else {
                    kept.extend_from_slice(t);
                }
            }
            eprintln!(
                "ok-extract: DROPCAVITY face tris {} -> {} dropped={}",
                mesh.indices.len() / 3,
                kept.len() / 3,
                dropped
            );
            mesh.indices = kept;
        }
        // aaWeightsHead.AssignedWeightsAndSetBounds remaps the SMR's own bone
        // list (component.bones[i].name) onto objHeadBone = p_cf_head_bone
        // (ChaControl.cs:8497 / AssignedAnotherWeights.cs:150). Use the face
        // SMR's own skeleton as the rebind source.
        let face_own_skel = parsed_head.skeleton(mesh.path_id);
        if std::env::var("OK_DIAG").is_ok() {
            eprintln!(
                "ok-extract: FACE own_skel={} head_skel={}",
                face_own_skel.as_ref().map(|s| s.names.len()).unwrap_or(0),
                head_skel.as_ref().map(|s| s.names.len()).unwrap_or(0)
            );
        }
        if std::env::var("OK_CHINDIAG").is_ok() {
            if let Some(ps) = face_own_skel.as_ref() {
                eprintln!("FACEOWN bones={}", ps.names.len());
                for (i, n) in ps.names.iter().enumerate() {
                    eprintln!("  own[{i}] {n}");
                }
            }
            if let Some(bi) = mesh.bone_idx.get(342) {
                eprintln!("RAW342 bi={bi:?} w={:?}", mesh.weights.get(342));
            }
            let mut low = 0usize;
            let mut hist = [0usize; 5];
            for w in &mesh.weights {
                let s = w[0] + w[1] + w[2] + w[3];
                let b = if s < 0.5 {
                    low += 1;
                    0
                } else if s < 0.9 {
                    1
                } else if s < 1.1 {
                    2
                } else {
                    3
                };
                hist[b] += 1;
            }
            eprintln!(
                "WEIGHTSUM n={} low<0.5={} mid={} ok={} hi={} ",
                mesh.weights.len(),
                hist[0],
                hist[1],
                hist[2],
                hist[3]
            );
        }
        let key = mesh.name.to_ascii_lowercase();
        let authored_fbs = HeadFbsInput {
            mouth:head_mouth_patterns.get(&key).map(|(_,p)|p.as_slice()),
            eyes:head_eye_patterns.get(&key).map(|(_,p)|p.as_slice()),
            eyebrow:head_eyebrow_patterns.get(&key).map(|(_,p)|p.as_slice()),
        };
        // The memo stores the entire mesh, including the original material and indices.
        let face_rig_key=if layer==0 { rig_key("face",&mesh) } else { None };
        rig_memo(face_rig_key, &mut mesh, |mesh| rig_mesh(
            mesh,
            "head",
            body_skel.as_ref(),
            head_skel.as_ref(),
            None,
            face_own_skel.as_ref(),
            None,
            Some(&authored_fbs),
            None,
        ));
        if std::env::var("OK_CHINDIAG").is_ok() {
            if let Some(sk) = head_skel.as_ref() {
                for n in [
                    "cf_J_ChinLow",
                    "cf_J_Chin_s",
                    "cf_J_ChinTip_Base",
                    "cf_J_CheekLow_s_L",
                    "cf_J_FaceLow_sx",
                    "cf_J_FaceBase",
                ] {
                    if let Some(w) = sk.world_tf(n) {
                        let p = crate::pose::mat_pos(&w);
                        eprintln!("CHINWORLD {n} {p:?}");
                    }
                }
            }
            let mut zero = 0usize;
            let mut tot = 0usize;
            for (i, p) in mesh.positions.iter().enumerate() {
                if p[1] < 1.34 && p[1] > 1.28 && p[0].abs() > 0.03 && p[0].abs() < 0.05 && p[2] > -0.01 {
                    tot += 1;
                    if tot <= 6 {
                        eprintln!(
                            "CHINVERT i={i} p={p:?} bi={:?} w={:?}",
                            mesh.bone_idx.get(i),
                            mesh.weights.get(i)
                        );
                        if let Some(sk) = head_skel.as_ref() {
                            if let Some(bi) = mesh.bone_idx.get(i) {
                                for b in bi {
                                    let name = sk.names.get(*b as usize).map(|s| s.as_str()).unwrap_or("?");
                                    eprintln!("  bone {b} {name}");
                                }
                            }
                        }
                    }
                    if mesh.bone_idx.get(i).map(|b| b[0] == 0).unwrap_or(false) {
                        zero += 1;
                    }
                }
            }
            eprintln!("CHINVERT side_n={tot} bone0={zero}");
        }
        // Material Editor's face MainTex replaces the draw texture after
        // CreateFaceTexture. Only bake the create shader when no replacement
        // is present for this material.
        if let Some(card) = parsed_card.as_ref() {
            profile_tick("genital+mouth+face prep", t_mark); t_mark = Instant::now();
            let t_face_tex = Instant::now();
            if let Some(png) = me_maintex(Some(&card.me_tex), outfit, "head", None, &mesh) {
                mesh.texture_png = Some(png.to_vec());
                crate::live_face::leave(png, game_root, card, || Some(None));
                // CreateFaceTexture has already installed its RT in the game
                // before MaterialEditor replaces it; no CPU bake is required.
                mark_runtime_main_texture(&mut mesh);
                mark_material_editor_main_texture(&mut mesh);
                eprintln!("ok-extract: face Material Editor MainTex applied bytes={}", png.len());
            } else if let Some(png) = compose_face_texture(
                game_root,
                &vanilla,
                &mod_catalog,
                card,
                &head_texs,
                &body_texs,
                // CreateFaceTexture writes the same card skinMainColor as the body.
                card.skin_color,
                card.skin_sub_color,
                outfit,
                &guid_index,
            ) {
                mesh.texture_png = Some(png);
                mark_runtime_main_texture(&mut mesh);
            } else {
                // A missing list row used to leave cf_O_face with the bundle's
                // empty render texture (solid black). Every card, mod head or
                // not, gets at least the skin colour.
                eprintln!(
                    "ok-extract: face compose failed headId={}, skin fallback",
                    card.head_id
                );
                mesh.texture_png = crate::unity::solid_png(skin_tint, 512, 512);
            }
            profile_tick("compose_face_texture", t_face_tex);
            check_preempted()?; // a background warm gives way to the card the user opens
            // MaterialEditor applies texture properties to the draw material
            // after CustomTextureControl has built the face MainTex.  The
            // card's face DetailMask can replace the bundle default entirely;
            // leaving the default here puts its green mask edge on the brow.
            // Sub-timings of `face overlays+emit`, the biggest piece of its own serial work in an original card's
            // chain (148 ms of 1264, 2026-11-25). Read them at `RAYON_NUM_THREADS=1` (第三节).
            let _seg_me = crate::unity::segment("face/me masks");
            if let Some([line, _]) = &face_detail { mesh.line_mask_png = line.clone(); mesh.runtime_textures.remove("_LineMask"); }
            if let Some(png) = me_texture(Some(&card.me_tex), outfit, "head", None, &mesh, "detailmask") {
                mesh.detail_mask_png = Some(png.to_vec());
                // Dropping the bundle's sampling record is right -- it described the bundle's texture, and this one
            // replaces it. **But the face's mask is still sRGB**, and for four attempts this `remove` was why
            // the flag never reached the picture: the entry was not overwritten with 0, it was absent, so the
            // renderer fell back to its own default (`srgb=0` in the audit). The mark was put at three other
            // sites first, each on a path the face does not take on the tree the reader uses (2026-12-12).
            mesh.runtime_textures.remove("_DetailMask");
            crate::material_editor::log_rt_site(
                "extract.me-detailmask-replaced", &mesh.name, "_DetailMask", None);
            crate::head_body::mark_face_detail_mask_srgb(&mesh.name.to_ascii_lowercase(), &mut mesh);
            crate::material_editor::log_rt_site("extract.me-detailmask-remarked", &mesh.name, "_DetailMask",
                mesh.runtime_textures.get("_DetailMask").copied());
            }
            if let Some(png) = me_texture(Some(&card.me_tex), outfit, "head", None, &mesh, "linemask") {
                mesh.line_mask_png = Some(png.to_vec());
            }
            if let Some(png) = me_texture(Some(&card.me_tex), outfit, "head", None, &mesh, "normalmap") {
                mesh.normal_map_png = Some(png.to_vec());
            }
            if let Some(png) = me_texture(Some(&card.me_tex), outfit, "head", None, &mesh, "alphamask") {
                mesh.alpha_mask_png = Some(png.to_vec());
            }
            drop(_seg_me);
        } else if let Some(png) = mesh.texture_png.as_ref() {
            if let Some(t) = crate::unity::tint_png(png, skin_tint) {
                mesh.texture_png = Some(t);
            }
        }
        if std::env::var("OK_FACE_SKIN").is_ok() {
            mesh.texture_png = crate::unity::solid_png(skin_tint, 64, 64);
        }
        if let Some(card)=parsed_card.as_ref() {
            { let _seg = crate::unity::segment("face/overlays");
              apply_native_face_overlays(game_root,&vanilla,&mod_catalog,card,&guid_index,outfit,&mut mesh); }
            let _seg = crate::unity::segment("face/skin draw");
            apply_native_skin_draw_settings(game_root,&mut mesh,card,outfit,false);
        }
        // main_skin clips min(max(r,1-_alpha_a),max(g,1-_alpha_b)) < 0.5 on the face too: a card's _AlphaMask
        // (Material Editor) cuts the scalp that would show through its hair. Disabled channels are whitened as for
        // the body, and the face draws masked like the body.
        let face_blend = { let _seg = crate::unity::segment("face/alpha blend"); face_alpha_blend(&mut mesh) };
        // The face's main mesh had no normal-map landing at all (ledger 264-27): its `_NormalMap` reached UE with no
        // record, and `KKRuntimeMaterial.cpp:325`'s `Linear=true` default sampled the bytes raw. Those bytes are the
        // author's sRGB picture -- bit-identical to the original's RT dump (264-25) -- so the shader read a flat
        // normal's 186 as 0.73 (y +0.46). It joins the head family (`head_body.rs:219-225`): bytes unchanged, the
        // record written explicitly as `[1,w,w,1,1]` (srgb, encoded mips), not left to a call-site default.
        if mesh.normal_map_png.is_some() && material_editor_converts_normals(game_root) {
            mark_face_normal_srgb(&mut mesh);
        }
        crate::mod_forward::post_texture("head", &mesh.name, outfit, &mut mesh.texture_png);
        let detail_normal = face_detail.as_ref().and_then(|[_, normal]| normal.clone()).map(|values| crate::head_body::face_detail_normal(mesh.mat.as_ref(), values));
        let _seg_emit = crate::unity::segment("face/emit");
        // **The source end of the forehead question** (`OK_FACE_NORMALS=1`). This is the face as we assembled
        // it, before anything crosses the ABI; `ffi.rs` prints the same two regions on the delivered side, so
        // the pair answers "did we transform the normals" with no shoot. The cheek region is the control -- it
        // already matches the reference, so a difference there would mean something else entirely.
        crate::material_editor::report_face_normal_regions(
            &mesh.name, "as_emitted", &mesh.positions, &mesh.normals);
        if layer!=0 {
            let source=mesh.name.to_ascii_lowercase();
            mesh.name=format!("cf_O_face_material_layer_{layer}");
            head_fbs_sources.insert(mesh.name.to_ascii_lowercase(),source);
        }
        let stem = if layer==0 { "head".into() } else { format!("head_material_layer_{layer}") };
        let (p, tex) =
            emit_part(out_dir, &mut session_parts, &stem, "head", &mesh, face_blend, false)?;
        if let (Some((png, said)), Some(part)) = (detail_normal, session_parts.last_mut()) {
            part.normal_detail = Some(png);
            if let Some(said) = said { part.runtime_textures.insert("_NormalMapDetail".into(), said); }
        }
        crate::material_editor::apply_me_shadow_color(parsed_card.as_ref(), outfit, "head", &mesh, &mut session_parts);
        crate::material_editor::report_skin_shade("head", &mesh);
        seen_meshes.insert(mesh.name.to_ascii_lowercase());
        parts.push(ManifestPart {
            role: "head".into(),
            path: p,
            guid: None,
            mesh: mesh.name.clone(),
            texture: tex,
            blend: face_blend.into(),
            unlit: true,
            ..Default::default()
        });
    }
    profile_tick("face overlays+emit", t_mark);
    check_preempted()?; // a background warm gives way to the card the user opens
    let mut seen_head = std::collections::HashSet::new();
    let t_hdet = Instant::now();
    // An OK Studio eyes pattern whose eye set shows a gag eye (ChaControl.ChangeEyesPtn): that object is built, with
    // the set's texture.
    let studio_eyes = crate::studio_status::current().and_then(|o| o.eyes_ptn).and_then(|p| crate::eye_set::eye_set(game_root, p));
    // Three passes, because the middle one is the expensive one and it is the only one that can run anywhere:
    // (1) pick the head details this card shows (needs `parsed_head` for each part's skeleton, and the dedup is
    // order-dependent), (2) give each its textures and rig — 63 of this stage's 70 ms at one thread, and nothing in
    // it touches another part — then (3) the eyeline shadow (needs `parsed_head` again) and the emit, in the
    // original order, because that order *is* the session's part order (`batch: emit (serial)` for the same reason).
    // Kill switch OK_SERIAL_HEAD_DETAIL=1 runs pass 2 one at a time, so the A/B differs only in the iterator.
    let mut head_jobs: Vec<(ExtractedMesh, Option<crate::pose::Skeleton>, String)> = Vec::new();
    for (mut mesh, copy_index) in head_meshes.iter().cloned().map(|mesh|(mesh,None))
        .chain(detail_layers.into_iter().enumerate().map(|(index,mesh)|(mesh,Some(index)))) {
        if let Some(card)=parsed_card.as_ref() { apply_me_material_identity(&mut mesh,card,outfit,"head",None); }
        let key = mesh.name.to_ascii_lowercase();
        // FBS target references are authoritative, including inactive tears
        // and arbitrarily named mod meshes. Visibility must not remove their
        // controller channels from the session.
        // The face renderer's further submeshes (pick_face): drawn with their own materials, like any head detail.
        // By the renderer's GameObject name, since a head mod may call the mesh anything (`face_020`): without
        // that, the face's further submeshes are all named `cf_O_face` and only the first survives `seen_head`.
        let face_submesh = crate::unity::head_part_name("head", &mesh).eq_ignore_ascii_case("cf_O_face")
            && mesh.submesh_index > 0;
        let fbs_target = face_submesh
            || head_mouth_patterns.contains_key(&key)
            || head_eye_patterns.contains_key(&key)
            || head_eyebrow_patterns.contains_key(&key);
        let shown_gag = studio_eyes.as_ref().is_some_and(|set| crate::eye_set::eye_reference(&mesh.name) >= 3
            && crate::eye_set::part_shown(set, &mesh.name) == Some(true));
        // Pupils of an eye set with an expression (hearts, stars): the texture they draw over themselves.
        if crate::eye_set::eye_reference(&mesh.name) == 2 {
            if let Some(png) = studio_eyes.as_ref().and_then(|set| crate::eye_set::expression_png(game_root, set)) { mesh.shader_extra_textures.insert("_expression".into(), png); }
        }
        if shown_gag {
            if let Some(png) = studio_eyes.as_ref().and_then(|set| crate::eye_set::gag_texture_png(game_root, set)) { mesh.texture_png = Some(png); }
            // Its sprite sheet flips, pulses and turns in the drawing (Koikano/sub_texture_animation).
            if let Some(set) = studio_eyes.as_ref().filter(|set| set.animates_gag()) { set.apply_gag_animation(mesh.mat.get_or_insert_with(Default::default)); }
        } else {
            if !fbs_target && !is_head_detail(&mesh.name) {
                continue;
            }
            if !fbs_target && is_hidden_part(&mesh.name) {
                continue;
            }
        }
        if std::env::var("OK_NOHEADDETAIL").is_ok() {
            continue;
        }
        if let Ok(skip) = std::env::var("OK_SKIP_DETAIL") {
            let ln = mesh.name.to_ascii_lowercase();
            if skip
                .split(',')
                .filter(|s| !s.is_empty())
                .any(|s| ln.contains(&s.to_ascii_lowercase()))
            {
                continue;
            }
        }
        if std::env::var("OK_SKIP_SCLERA").is_ok() {
            let ln = mesh.name.to_ascii_lowercase();
            if (ln == "cf_ohitomi_l" || ln == "cf_ohitomi_r") {
                continue;
            }
        }
        // Named apart from the face (the renderer treats `cf_O_face` with a skin shader as the face: overlays, normals),
        // its face expressions still read from the face renderer's blend shapes.
        if face_submesh {
            mesh.name = format!("cf_O_face_sub{}", mesh.submesh_index);
            head_fbs_sources.insert(mesh.name.to_ascii_lowercase(), key.clone());
        }
        if let Some(index)=copy_index {
            mesh.name=format!("{}_material_layer_{index}",mesh.name);
            head_fbs_sources.insert(mesh.name.to_ascii_lowercase(),key.clone());
        }
        let head_key = mesh.name.to_ascii_lowercase();
        if !seen_head.insert(head_key.clone()) || !seen_meshes.insert(head_key) {
            continue;
        }
        let part_skel = parsed_head.skeleton(mesh.path_id);
        if std::env::var("OK_WDIAG").is_ok() && mesh.name.to_ascii_lowercase().contains("hitomi") {
            for i in 0..mesh.bone_idx.len().min(3) {
                let b = mesh.bone_idx[i];
                let w = mesh.weights.get(i).copied().unwrap_or([0.0; 4]);
                let n0 = part_skel
                    .as_ref()
                    .and_then(|s| s.names.get(b[0] as usize).cloned())
                    .unwrap_or_default();
                let n1 = part_skel
                    .as_ref()
                    .and_then(|s| s.names.get(b[1] as usize).cloned())
                    .unwrap_or_default();
                eprintln!(
                    "ok-extract: RAWWD {} v{i} i={:?} w={:?} n0={} n1={}",
                    mesh.name, b, w, n0, n1
                );
            }
        }
        if std::env::var("OK_DIAG").is_ok() {
            // `spread=` because the count alone cannot answer the question it keeps being asked: 298 copies of
            // one direction and 298 different ones both print `normals=298`, and the family that draws eyeline,
            // kage and mayuge shades **only** through `N·L` into `_RampG`
            // (`ForgeEyeWhiteLodProgram.inl:33-42`) -- so a uniform normal is a uniform part by construction.
            let (spread, dirs) = crate::material_editor::normal_spread(&mesh.normals);
            eprintln!(
                "ok-extract: HDET {} path={} partskel={} binds={} verts={} normals={} spread={spread:.1}deg \
                 dirs={dirs}",
                mesh.name,
                mesh.path_id,
                part_skel.as_ref().map(|s| s.names.len()).unwrap_or(0),
                mesh.bind_poses.len(),
                mesh.positions.len(),
                mesh.normals.len()
            );
        }
        let mesh_key = mesh.name.to_ascii_lowercase();
        head_jobs.push((mesh, part_skel, mesh_key));
    }

    // Pass 2. A memo hit is taken here on the open's own thread, because `view_memo` is thread-local (its IN_VIEW
    // flag is only set on this one): doing it on a worker would quietly stop memoising and make every later garment
    // state of this outfit pay the textures again. So only the misses are handed out, and they are stored back here
    // under the same keys as before — including the rule that a value made while the strict open met a gap is not
    // kept (the worker reports its own `gaps_on_thread`, which is what that rule has always compared).
    let mesh_keys: Vec<String> = head_jobs.iter().map(|(_, _, key)| key.clone()).collect();
    let memo_keys: Vec<Option<String>> = head_jobs
        .iter()
        .map(|(mesh, _, _)| {
            parsed_card.as_ref().filter(|_| studio_eyes.is_none()).map(|card| {
                format!("head_detail|{:016x}|{outfit}|{}|{}", card.source_digest, mesh.name, mesh.path_id)
            })
        })
        .collect();
    let mut prepared: Vec<Option<ExtractedMesh>> = memo_keys
        .iter()
        .map(|key| key.as_ref().and_then(|key| crate::entries::view_memo_get::<ExtractedMesh>(key)))
        .collect();
    let mut slots: Vec<Option<(ExtractedMesh, Option<crate::pose::Skeleton>, String)>> =
        head_jobs.into_iter().map(Some).collect();
    let _ = &mesh_keys;
    let todo: Vec<(usize, (ExtractedMesh, Option<crate::pose::Skeleton>, String))> = slots
        .iter_mut()
        .enumerate()
        .filter(|(i, _)| prepared[*i].is_none())
        .filter_map(|(i, slot)| slot.take().map(|job| (i, job)))
        .collect();
    // Textures and rig of one head detail: what `resolve_head_detail_texture` and `rig_mesh` do to that mesh alone.
    let prepare_one = |mesh: ExtractedMesh, part_skel: Option<crate::pose::Skeleton>, key: &str| {
        let _seg = crate::unity::segment("head_detail/prepare");
        let authored_fbs = HeadFbsInput {
            mouth: head_mouth_patterns.get(key).map(|(_, p)| p.as_slice()),
            eyes: head_eye_patterns.get(key).map(|(_, p)| p.as_slice()),
            eyebrow: head_eyebrow_patterns.get(key).map(|(_, p)| p.as_slice()),
        };
        let gaps_before = crate::okstrict::gaps_on_thread();
        let mut mesh = mesh;
        crate::card_plugins::apply_edit_fangs(&mut mesh, parsed_card.as_ref().and_then(|c| c.edit_fangs));
        {
            let _seg = crate::unity::segment("head_detail/prepare/rig");
            rig_mesh(&mut mesh, "head", body_skel.as_ref(), head_skel.as_ref(), None, part_skel.as_ref(), None,
                Some(&authored_fbs), None);
        }
        // OK_SKIP_HDET_TEX=1 is a measurement switch: it leaves every head detail (eyes, brows, lines, teeth,
        // tongue) **without its texture**, so the output is wrong. It exists to price this call — 63 of the 70 ms
        // at one thread — by asking what making it free would buy: 8 threads −0.015 s, 2 threads −0.135 s
        // (2026-11-19, `Docs/CARD_OPEN_PERF_20261117.md` 第四节). Never set it outside an A/B.
        if let Some(card) = parsed_card.as_ref().filter(|_| std::env::var_os("OK_SKIP_HDET_TEX").is_none()) {
            let _seg = crate::unity::segment("head_detail/prepare/texture");
            resolve_head_detail_texture(game_root, &vanilla, &mod_catalog, card, &guid_index, outfit, &mut mesh,
                &head_texs, &body_texs);
        }
        // **量测用（2026-12-14）**：那条 `resolve_head_detail_texture` 回来之後，这个部件的
        // `_MainTex` **到底是什麼**。今晚三次在没有这个读數的情况下推成因，三次都错 ——
        // `has_tex=false` 是**进入那支函式之前**的状态，而到这里它可能已经是 `Some`，
        // 所以底下那串 `is_none()` 的替代分支一次都没走（`substituted` 0 笔）。
        // 印：有没有、几个 byte、PNG 的 IHDR 宽高。只对眼线／眉毛／鼻线那一族，一张卡几行。
        if std::env::var_os("OK_HDET_TEX").is_some() {
            let ln = mesh.name.to_ascii_lowercase();
            if ln.contains("eyeline") || ln.contains("mayuge") || ln.contains("nose") {
                let d = mesh.texture_png.as_ref().map_or("none".to_string(), |b| {
                    let wh = if b.len() >= 24 {
                        format!("{}x{}",
                            u32::from_be_bytes([b[16], b[17], b[18], b[19]]),
                            u32::from_be_bytes([b[20], b[21], b[22], b[23]]))
                    } else { "?".into() };
                    format!("{}B/{wh}", b.len())
                });
                crate::profile::line(format!(
                    "ok-extract: HDET-TEX part={} maintex={d} shader={:?}",
                    mesh.name, mesh.mat.as_ref().map(|m| m.shader.clone())));
                // `OK_HDET_TEX=<目录>` 时连贴图一起倒出来：**那三张卡的 eyeline 都拿到了真的
                // 512×512 图**，所以「黑」只可能来自那张图的内容或後面的乘法 —— 而这两者
                // 只有把图看一眼才分得开。
                if let Ok(dir) = std::env::var("OK_HDET_TEX") {
                    if dir.len() > 1 {
                        let _ = std::fs::create_dir_all(&dir);
                        if let Some(b) = mesh.texture_png.as_ref() {
                            let p = std::path::Path::new(&dir).join(format!("{}.maintex.png", mesh.name));
                            let _ = std::fs::write(p, b);
                        }
                    }
                }
            }
        }
        if mesh.texture_png.is_none() {
            let ln = mesh.name.to_ascii_lowercase();
            if ln.contains("hitomi") {
                mesh.texture_png = simple_iris_png();
            } else if ln.contains("noseline") || ln.contains("nose") {
                // **Nothing drawn, and the reference is why.** With the mod absent the original has no texture
                // here, and the reference shots have **no band at all**: the strip minus its sides is 0 on c06 and
                // +0.9 on c12, while ours was -31 and -35.9 with the dark translucent quad this line used to
                // substitute (B's 264-167 / `d8688fb59`, numbers off the images; controls c01 -0.5, c09 +0.1, so
                // the band really was only on the two cards whose nose mod is missing).
                //
                // Alpha 0 is what makes it invisible, and `ForgeNoseProgram.inl` is the whole reason: that family
                // has **no `_Cutoff` clip**, its one output alpha is `o0.w = r0.w * cb0[3].w` (`:10`) -- the
                // texture's own alpha times `_Color.a` -- so a=0 draws nothing while a=0.35 drew 35% of a dark
                // quad, which is exactly the -31 measured. Note the declared default is **not** the answer here:
                // Unity's `black` is *opaque* black, and through `o0.xyz = _Color*(1-R) + G` (`:9`) it paints a
                // solid `_Color` band -- which is what the shoot saw when the arm substituted the declaration
                // ("the nose band went from grey to white"). So this family's correct behaviour is "do not draw",
                // not "use the declaration"; the acceptance is the number, not the implementation path.
                mesh.texture_png = crate::unity::solid_png([0.0, 0.0, 0.0, 0.0], 32, 32);
            } else if ln.contains("eyeline") && ln.ends_with("_kage") {
                // **Not in this cut.** The shadow slot keeps today's behaviour: with the declaration substituted
                // the shoot measured the black group matching (0,0,0) but the white group getting an almost
                // invisible pale skin ring and the lilac group an opaque peach one, because its `_Color` is the
                // skin tone and the ambient-shadow term runs at full strength (readings 四十九/五十三). It needs
                // the recipe branch (ME swaps this slot to KKUTS on the white group) and the alpha together, so
                // moving it with this cut would trade one family for another.
                mesh.texture_png = crate::unity::solid_png([0.0, 0.0, 0.0, 0.0], 32, 32);
            } else if ln.contains("eyeline") || ln.contains("mayuge") {
                // **The shader's declared default, which for this family is an opaque white texture** --
                // `toon_eyew_lod0` declares `_MainTex` with `deftex=white` (`ForgeEyeWhiteLodBindings.inl:17`),
                // and that is also what Unity hands a null property, so the original draws a solid stroke in
                // `eyelineColor` (black on the black group). This line used to substitute a **transparent** quad
                // instead: a third behaviour that is neither the original's nor a declaration, and since
                // `ForgeEyeWhiteLodProgram.inl:9-13` clips on `r0.w - 0.5`, every texel was clipped and the whole
                // part drew nothing -- the missing ring on 8 of the 12 KK reference cards (readings 四十/四十五).
                // The shoot measured the declaration substituted: black group 2/2 on (0,0,0) with the right ring
                // shape. Same rule the teeth below have always used.
                //
                // **Last resort only, since 2026-12-11 (B's 264-168).** The substitute for these two families is
                // written inside `head_body.rs`'s missing-texture branch now, where the slot colour is in scope
                // and gets baked in -- written here it is *white*, which is what the shoot measured: c09's ring
                // (255,255,255) against a (0,0,0) reference, c12's eyebrow white against (169,156,168). This
                // branch is only reached when that one did not run at all (no `head_detail_source_spec` for the
                // part, so no colour to bake either), and then an opaque white ring is still better than a
                // transparent one that the `_Cutoff` clip erases entirely.
                mesh.texture_png = crate::unity::solid_png([1.0; 4], 8, 8);
            } else if ln.contains("tooth") || ln.contains("canine") || ln.contains("tang") {
                // A missing source MainTex uses the shader's white default.
                mesh.texture_png = crate::unity::solid_png([1.0; 4], 8, 8);
            }
        }
        (mesh, crate::okstrict::gaps_on_thread() == gaps_before)
    };
    let made: Vec<(usize, ExtractedMesh, bool)> = {
        static SERIAL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let run_one = |(i, (mesh, part_skel, key)): (usize, (ExtractedMesh, Option<crate::pose::Skeleton>, String))| {
            let (mesh, keep) = prepare_one(mesh, part_skel, &key);
            (i, mesh, keep)
        };
        if *SERIAL.get_or_init(|| std::env::var_os("OK_SERIAL_HEAD_DETAIL").is_some()) {
            todo.into_iter().map(run_one).collect()
        } else {
            // In the open's own pool (oklib::pack_parallel), as every other parallel step of an open that reads the card:
            // on rayon's shared pool these threads reached the card only through pack_scope's fallback, which works while
            // it is the one card opening. The street opens five at once: the head-detail textures found no scope, missed
            // the card's tree answers (okLt "override") and scanned the whole mods tree, and the last card still opening
            // was charged ~4000 gaps ("GAMEFS zip mods/sideloader modpack - animations/...", 2026-11-23).
            use rayon::prelude::*;
            crate::oklib::pack_parallel(|| todo.into_par_iter().map(run_one).collect())
        }
    };
    for (i, mesh, keep) in made {
        if keep {
            if let Some(key) = &memo_keys[i] {
                crate::entries::view_memo_put(key.clone(), mesh.clone());
            }
        }
        prepared[i] = Some(mesh);
    }

    // Pass 3. The eyeline shadow needs `parsed_head` (a ParsedBundle is !Send, second节 BUNDLE_CACHE), and it is
    // only 4 ms, so it stays here; the emit order is the session's part order.
    for (i, mesh) in prepared.into_iter().enumerate() {
        let Some(mesh) = mesh else { continue };
        let key = memo_keys[i].clone();
        // Unity draws extra materials on the last submesh. rendEyelineUp has
        // materials[1]=EyelineShadowTex * skinMainColor (ChaControl.cs:4046/4073).
        let ln = mesh.name.to_ascii_lowercase();
        let kage = {
            let _seg = crate::unity::segment("head_detail/prepare/kage");
            parsed_card.as_ref().filter(|_| ln.contains("eyeline") && !ln.contains("low")).and_then(|card| {
                let make = || {
                    // ChaControl.ChangeSettingEyelineUp assigns slot0 and slot1 separately. Preserve slot1
                    // identity before looking up ME MainTex/Color; the stroke's replacement belongs only to slot0.
                    let mut kage = eyeline_shadow_mesh(&parsed_head, &mesh);
                    resolve_head_detail_texture(game_root, &vanilla, &mod_catalog, card, &guid_index, outfit,
                        &mut kage, &head_texs, &body_texs);
                    kage
                };
                match key.as_ref() {
                    Some(key) => Some(crate::entries::view_memo(format!("{key}|kage"), make)),
                    None => Some(make()),
                }
            })
        };
        let key = mesh_keys[i].clone();
        let stem = format!("head_{}", sanitize(&mesh.name));
        seen_meshes.insert(mesh.name.to_ascii_lowercase());
        let (blend, unlit) = blend_for_mesh("head", &mesh);
        // **Its material, not its texture** (`kage_is_a_part`): `eyeline_shadow_mesh` clears `_MainTex` on
        // purpose to match the original's null, and a null `_MainTex` samples opaque white on both sides, so
        // the old `texture_png.is_some()` gate deleted the part outright instead of reproducing it.
        // **And the two sides reach that white by different routes, so read the match carefully.** The
        // original's kage material (`cf_m_eyeline_kage`, `toon_eyew_lod0`) ships a null `_MainTex` of its own,
        // which is why clearing ours matches it for every card -- we are not implementing the `99999999`
        // rule here, and on a card whose eyeline mod is missing the original arrives at the same white from
        // that other direction entirely (`head_body.rs`'s taken-off branch). Two consequences: **removing
        // this clear stops the kage being solid**, a regression that will look unrelated to whatever change
        // removes it; and **a kage whose texture a mod or MaterialEditor does supply would be drawn solid
        // white by us while the original draws that texture** -- unmeasured, and the one case this
        // unconditional clear can get wrong (2026-12-12, Docs/PAIN_POINTS_IMPL_1_4_5_9_20261207.md §AR158).
        //
        // **And then the picture said both sides draw it, which is why this clear is still here.** Measured
        // side by side on c12 (B 線 2026-12-12): the kage band is 178,161,159 on the original against
        // 177,161,162 on ours, over 128 px against 127 -- same colour, same area. The original's `_MainTex`
        // is a runtime RenderTexture whose alpha **mean** is 1.93/255, which looks like "all of it is clipped
        // away" and is not: the strip the band sits on is opaque, and setting the original's kage `_Color`
        // red moves those same 128 px. **A texture's overall mean does not answer what one band on it is.**
        // So the difference here is real (we deleted a texture the original has) and has no consequence on
        // this card. **Reopen it when a card's kage band differs from the original by more than 3 in any
        // RGB channel** -- that is the reading that would say the colour stopped matching. The catalogue
        // side of the same fact -- which categories keep drawing from the runtime composite even though the
        // catalogue id is `99999999` -- is tabulated in the ledger (PAIN_POINTS_IMPL_1_4_5_9_20261207.md,
        // the 414 entry). It lived here as a table and a gate for a few hours; both were taken out again
        // when hiding that layer turned out to change nothing anyone can see.
        // **眼线自己没画出来时，连它的阴影层一起不发。**（使用者 2026-12-15）
        //
        // **＊这是蓄意偏离原作，不是还原它。＊** 原作那条路不检查：`GetTexture` 查不到回 null、
        // `SetTexture(property, null)` 照设（`ChaControl.cs:3372/:3408`），落到 shader 宣告的
        // `_MainTex -> white` 乘 `_Color`（`ForgeAlphaBindings.inl:95-99`）⇒ **原作就是画一块实色**。
        // 我们不画，只因为它在脸上糊成**一块带直角边、看不出是什麼的色块**（使用者截图里那两块淡紫），
        // 而使用者定了「整合完不能有这种明显的实色 bug」。**下一个人不要把它当 bug「修回去」。**
        //
        // **条件为什麼是「眼线自己没解析到」，而不是「这个槽被判 taken off」**：
        // 我第一版把闸放在 `head_body.rs` 的 taken-off 分支里，而**那条分支健康卡也会走到**
        // —— c01 的眼线解析得到、kage 却照样被判 taken off ⇒ **它的 kage 被误删了**。
        // 画面上看不出来（健康卡的 kage 近乎不可见，B 线量过「藏它只动 5 px」），
        // 但 **`manifest.json` 的部件清单变了**：旧行为有 `cf_O_eyeline_kage`，改後没有。
        // ⇒ **像素没变不等於没影响** —— 那一版的 c01／c08／c12「各 0 px」证明的是
        // 「这一帧看不出来」，不是「没改到东西」。**改到「发不发部件」时，第一个要比的是清单。**
        //
        // 所以闸移到这里：这一层的存废跟着**眼线自己**走——眼线被判定不画（贴图被替成那张
        // 全透明的 8×8，`head_body.rs` 的 `written[3]==0`）才不发 kage；眼线画得出来就照发。
        // `OK_HEAD_DETAIL_SOLID=1` 回到旧行为，反面测试用。
        let eyeline_not_drawn = !ln.ends_with("_kage")
            && mesh.texture_png.is_some()
            && mesh.texture_png == crate::unity::solid_png([0.; 4], 8, 8)
            && !std::env::var("OK_HEAD_DETAIL_SOLID").is_ok_and(|v| v == "1");
        // **只有真的收掉一个 kage 时才响。** 第一版把这行放在 `eyeline_not_drawn` 底下就印，
        // 而那个条件对**每一个**贴图被替成全透明 8×8 的头部网格都成立 —— 包括根本没有 kage 的那些
        // （`cf_O_eyeline_low` 这类）⇒ c01／c02 的 kage **明明发出去了**，log 却说 `not emitted`。
        // **一个在没发生时也会响的警报，比不响更糟**：它会让下一个人去查一件没发生的事。
        if eyeline_not_drawn && kage.is_some() {
            crate::profile::line(format!(
                "ok-extract: head detail {} kage: **not emitted, because its eyeline was unresolved and is \
                 not drawn** -- a solid filling the eye-socket quad is a slab, not a shadow (deliberate \
                 deviation; OK_HEAD_DETAIL_SOLID=1 restores the old behaviour)", mesh.name));
        }
        if let Some(kage) = kage.filter(|_| !eyeline_not_drawn)
            .filter(|kage| crate::head_body::kage_is_a_part(kage)) {
            // slot1 is its own material (eyeline_shadow_mesh keeps it), so its blend is its own too. Taking the
            // stroke's dropped the whole part on kks_Saria: Material Editor had given her stroke the KKUSS shader
            // (masked, lit), while the shadow stayed Koikano/main_eyew, and the shared runtime recipe knows that
            // shader only as a translucent unlit part — "Unsupported shared material family: part cf_O_eyeline_kage
            // (head, shader Koikano/main_eyew)" (2026-11-18).
            let (blend, unlit) = blend_for_mesh("head", &kage);
            head_fbs_sources.insert(kage.name.to_ascii_lowercase(), key.clone());
            // **The ring's shape, as the mechanism defines it.** With the configured ramp a hard step, this
            // part's drawn colour is decided per vertex by `N·L` against 0.5 -- so the split below is the
            // shape, and it is comparable with the reference's picture without choosing a threshold of our own.
            crate::material_editor::report_ndotl_split(&kage.name, "as_prepared", &kage.normals);
            eprintln!("ok-extract: KAGE {} slot1={}",kage.name,
                kage.mat.as_ref().map(|m|m.name.as_str()).unwrap_or(""));
            let kstem = format!("head_{}", sanitize(&kage.name));
            let (kp, ktex) = emit_part(
                out_dir,
                &mut session_parts,
                &kstem,
                "head",
                &kage,
                &blend,
                unlit,
            )?;
        // The kage is its own emit site, and cf_m_eyeline_kage is a material cards do override
        // (luo_tianyi_sg carries one).
        crate::material_editor::apply_me_shadow_color(parsed_card.as_ref(), outfit, "head", &kage, &mut session_parts);
            parts.push(ManifestPart {
                #[cfg(test)]
                source_mesh: Some(mesh.name.clone()),
                role: "head".into(),
                path: kp,
                guid: None,
                mesh: kage.name.clone(),
                texture: ktex,
                blend: blend.clone(),
                unlit,
                ..Default::default()
            });
        }
        let (p, tex) = { let _seg = crate::unity::segment("head_detail/emit");
            emit_part(out_dir, &mut session_parts, &stem, "head", &mesh, &blend, unlit)? };
        // **The card's MaterialEditor shade colour, which only the clothes path was applying.**
        // `push.rs:659` does exactly this for clothes and accessories; the head details are emitted here
        // instead, so every ME `shadowcolor` a card sets on a head material was being dropped -- and cards set
        // them in quantity (of `luo_tianyi_gsf`'s 109 ME colour entries, 72 are `shadowcolor`, and
        // `luo_tianyi_sg` has one on `cf_m_mayuge_00`, the eyebrow). That is the mechanism behind the shade
        // colours B line measured as ours-wrong where the original is neither our value nor the family's
        // declared default: c06's brow (0.842, 0.879, 0.900) and c08's 0.835 grey are not any shader's default,
        // so they can only have come from the card. (c12's kage is the other sub-cause -- the ME *shader*
        // switch, where the new shader's own default is what the original keeps.)
        // The property is stored without a leading underscore (`ShadowColor` -> key `shadowcolor`), which is
        // why a lookup spelled `_ShadowColor` finds nothing; `me_shadow_color` already spells it correctly.
        crate::material_editor::apply_me_shadow_color(
            parsed_card.as_ref(), outfit, "head", &mesh, &mut session_parts);
        parts.push(ManifestPart {
            role: "head".into(),
            path: p,
            guid: None,
            mesh: mesh.name.clone(),
            texture: tex,
            blend,
            unlit,
            ..Default::default()
        });
    }
    profile_tick("head_detail meshes", t_hdet);
    check_preempted()?; // a background warm gives way to the card the user opens

    let t_ctx = Instant::now();
    let mut accessory_context=None;
    if let Some(card) = parsed_card.as_ref() {
        let context=std::sync::Arc::new(crate::accessory_extract::Context {
            schema:1,dependencies:crate::accessory_extract::Context::dependencies(card,outfit)?,
            body:body_skel.clone(),head:head_full_skel.as_ref().or(head_skel.as_ref()).cloned(),
            head_textures:head_texs.clone(),body_textures:body_texs.clone(),
            hair_gloss:selected_hair_gloss.as_ref().map(|g|g.0.clone()),
            hair_gloss_sampling:selected_hair_gloss.as_ref().map(|g|[g.1.filter,g.1.wrap_u,g.1.wrap_v,i32::from(g.1.srgb),i32::from(g.1.mip_count>1)]),
        });
        accessory_context=Some(context.clone());
        // OK_FIRSTLOAD=A2: the item passes below keep their meshes here; flushed after the subclothes.
        let mut push_batch = PushBatch::default();
        manifest.card = card_path.map(|path|path.to_string_lossy().into_owned()).unwrap_or_default();
        manifest.marker = card.marker.clone();
        manifest.lastname = card.lastname.clone();
        manifest.firstname = card.firstname.clone();
        manifest.nickname = card.nickname.clone();
        manifest.head_id = card.head_id;
        manifest.hair_ids = card.hair_ids;
        manifest.shape_face = card.shape_face.clone();
        manifest.shape_body = card.shape_body.clone();
        manifest.clothes_ids = card.clothes_ids.clone();
        manifest.hair_color = display_hair(card.hair_color);
        manifest.skin_color = skin_tint;
        manifest.clothes_color = card.clothes_color;
        manifest.sub_parts_id = card.sub_parts_id.clone();
        manifest.outfit = outfit;
        manifest.mapped_sliders = vec!["bone_morph ShapeBodyInfoFemale+ShapeHeadInfoFemale".into()];
        manifest.unmapped_face.clear();
        manifest.unmapped_body.clear();
        let index = &guid_index;
        let mut zip_lists: std::collections::HashMap<String, std::sync::Arc<ChaListCatalog>> =
            std::collections::HashMap::new();
        let mut seen_part = std::collections::HashSet::new();
        // Accessory slots already emitted by the KKEx resolve pass, so the
        // vanilla `ChaFileAccessory.parts` pass does not drop the 2nd slot when
        // two slots share the same item id (e.g. the miko sleeve's L/R halves).
        let mut acc_slots_done: std::collections::HashSet<usize> =
            std::collections::HashSet::new();
        let want_outfit = outfit_prefix(outfit);
        profile_tick("accessory context+manifest", t_ctx);
        check_preempted()?;
        // A conversion's garment-state variant of an outfit (state_variant_open) is opened only for what the other
        // garment states read; hair and accessories read the same in every state, and the outfit's own open read them.
        let hair_and_accessories = !crate::state_variant_open() && !crate::looks::only_her();
        if hair_and_accessories {
        let t_res = Instant::now();
        for resolve in &card.resolves {
            check_preempted()?; // a background warm gives way to the card the user opens
            if !is_mesh_category(resolve.category_no) {
                continue;
            }
            // **The head is not a part this loop draws.** It has its own path above -- the one that resolves the
            // face texture, the shape keys and the blend-shape channels -- and pushing the head mod's prefab here
            // as well puts a second head inside the first. It read as "the mod head is drawn" for as long as the
            // head path was keeping the vanilla head for these cards: `Koikatu_F_20230402223052486_Haruno
            // Chika.png` came out with 26 head parts, a vanilla face and a mod face over it, which is the picture
            // the packaged build drew (2026-12-17). A card whose head mod cannot be adopted wears the vanilla
            // head, as the original does when the mod is absent -- not both.
            //
            // **Only when that path did wear it**: a head prefab this loop would push and the head path could not
            // adopt is the card's only head, and skipping it unconditionally would leave the card with the
            // vanilla head and nothing of its own.
            if resolve.category_no == 100 && head_from_list_adopted {
                continue;
            }
            let p = resolve.property.to_ascii_lowercase();
            if p.contains("outfit") && !p.contains(&want_outfit) {
                continue;
            }
            let role_early = role_for_category(resolve.category_no, &resolve.property);
            if role_early.starts_with("clothes") {
                continue;
            }
            if role_early.starts_with("acc") {
                if let Some(si) = accessory_slot_from_property(&resolve.property) {
                    acc_slots_done.insert(si);
                    // An OK Studio state switches the slot off (ChaFileStatus.showAccessory): not loaded.
                    if crate::studio_status::accessory_hidden(si) { continue; }
                }
            }
            if is_dummy_part("", Some(&resolve.name)) {
                continue;
            }
            let key = format!("{}:{}:{}", resolve.category_no, resolve.slot, resolve.property);
            if !seen_part.insert(key) {
                continue;
            }
            let zip_path = guid_path(&index, &resolve.mod_id);
            if zip_path.is_none() {
                manifest.missing.push(resolve.mod_id.clone());
            }
            let entry = lookup_entry(
                &vanilla,
                &mut zip_lists,
                zip_path.map(|p| p.as_path()),
                &resolve.mod_id,
                resolve.category_no,
                resolve.slot,
                resolve.local_slot,
            );
            let Some(entry) = entry else {
                if zip_path.is_some() {
                    let dummy = ListEntry {
                        category_no: resolve.category_no,
                        id: resolve.slot,
                        name: resolve.name.clone(),
                        main_ab: String::new(),
                        main_data: String::new(),
                        main_tex: String::new(),
                        parent: String::new(),
                        extra: Default::default(),
                    };
                    let role = role_for_category(resolve.category_no, &resolve.property);
                    if role.starts_with("acc") {
                        let source=crate::accessory_extract::Source {entry:dummy.clone(),zip:zip_path.cloned(),guid:Some(resolve.mod_id.clone()),
                            category:resolve.category_no,id:resolve.slot,property:resolve.property.clone(),display:resolve.name.clone(),missing_entry:true};
                        crate::accessory_extract::emit(game_root,card,outfit,&source,&context,out_dir,&mut parts,&mut session_parts,&mut seen_meshes,Some(&mut push_batch))?;
                        continue;
                    }
                    let shake_enabled = if (101..=104).contains(&resolve.category_no) && role.contains("hair") && !role.contains("acc") {
                        !card.hair_parts[(resolve.category_no - 101) as usize].no_shake
                    } else if role.contains("acc") {
                        accessory_slot_from_property(&resolve.property)
                            .and_then(|s| card.accessory.get(s)).is_none_or(|p| !p.no_shake)
                    } else { true };
                    let (mut meshes, part_skel) = meshes_for_entry_shake(
                        game_root, zip_path.map(|p| p.as_path()), &dummy, shake_enabled);
                    if role.contains("hair") && !role.contains("acc") {
                        set_selected_hair_gloss(&mut meshes, selected_hair_gloss.as_ref().map(|g|g.0.as_slice()), parsed_card.as_ref());
                        if (101..=104).contains(&resolve.category_no) {set_hair_part_materials(&mut meshes,&card.hair_parts[(resolve.category_no-101) as usize]);}
                    }
                    apply_me_material_layout(&mut meshes, card, outfit, role, Some(&resolve.property));
                    let pk = parent_for_part(card, &resolve.property, "", role);
                    let acc_local = acc_local_for(card, &resolve.property);
                    push_meshes(
                        &mut parts,
                        &mut session_parts,
                        out_dir,
                        game_root,
                        role,
                        meshes,
                        Some(resolve.slot),
                        Some(resolve.category_no),
                        Some(resolve.mod_id.clone()),
                        Some(resolve.property.clone()),
                        Some(resolve.name.clone()),
                        body_skel.as_ref(),
                        head_full_skel.as_ref().or(head_skel.as_ref()),
                        pk.as_deref(),
                        if role.contains("hair") && !role.contains("acc") {
                            Some(hair_cols_for(card, resolve.category_no))
                        } else {
                            None
                        },
                        &mut seen_meshes,
                        part_skel.as_ref(),
                        acc_local.as_ref(),
                        Some(&card.me_renderer_off),
                        Some(&card.me_tex),
                        Some(&card.me_color),
                        Some(&card.me_shader),
                        Some(&card.me_float),
                        outfit,
                        None,
                        accessory_assignment(game_root,zip_path.map(|p|p.as_path()),&dummy).as_ref(), None, Some(&mut push_batch),
                    )?;
                } else {
                    // The card names a mod for this slot and nothing here declares that GUID: no entry, no archive,
                    // nothing built, and until now not a word either. This is how kks_Saria lost all thirteen of her
                    // hair accessories under a base library (outfit_gaps.rs `report_empty_slot`).
                    crate::outfit_gaps::report_empty_slot(outfit, role_early, resolve.category_no, resolve.slot,
                        &resolve.mod_id, "", "no archive here declares its GUID");
                }
                continue;
            };
            let role = role_for_category(resolve.category_no, &resolve.property);
            if role.starts_with("clothes") {
                continue;
            }
            if role.starts_with("acc") {
                // `ChangeAccessoryNoAsync` instantiates nothing for a `p_dummy` entry, and a mod whose whole point is
                // an empty slot ships exactly that ([DokEnkephalin]NoHairAccs, `enk.acc.bald`: the bald accessory).
                // The slot below the resolve pass has always checked this; here only the resolve's own name was
                // checked, so those slots reached the extraction, made nothing, and were reported as missing parts.
                if is_dummy_part(&entry.main_data, Some(&entry.name)) {
                    eprintln!("ok-extract: skip dummy accessory cat={} id={} guid={} {}", resolve.category_no, resolve.slot, resolve.mod_id, entry.name);
                    continue;
                }
                let source=crate::accessory_extract::Source {entry:if resolve.by_number {crate::accessory_extract::by_number(entry.clone())} else {entry.clone()},zip:zip_path.cloned(),
                    guid:Some(resolve.mod_id.clone()),category:resolve.category_no,id:resolve.slot,
                    property:resolve.property.clone(),display:if resolve.name.is_empty(){entry.name.clone()}else{resolve.name.clone()},missing_entry:false};
                crate::accessory_extract::emit(game_root,card,outfit,&source,&context,out_dir,&mut parts,&mut session_parts,&mut seen_meshes,Some(&mut push_batch))?;
                continue;
            }
            let (mut meshes, part_skel) = meshes_for_entry_shake(game_root, zip_path.map(|p|p.as_path()), &entry,
                !(101..=104).contains(&resolve.category_no)||!card.hair_parts[(resolve.category_no-101) as usize].no_shake);
            if role.contains("hair") && !role.contains("acc") {
                set_selected_hair_gloss(&mut meshes, selected_hair_gloss.as_ref().map(|g|g.0.as_slice()), parsed_card.as_ref());
            }
            let display = if resolve.name.is_empty() {
                entry.name.clone()
            } else {
                resolve.name.clone()
            };
            let pk = parent_for_part(card, &resolve.property, &entry.parent, role);
            let acc_local = acc_local_for(card, &resolve.property);
            let tint = if role.contains("hair") && !role.contains("acc") {
                Some(hair_cols_for(card, resolve.category_no))
            } else {
                None
            };
            if (101..=104).contains(&resolve.category_no) && role.contains("hair") {
                set_hair_part_materials(&mut meshes,&card.hair_parts[(resolve.category_no - 101) as usize]);
            }
            apply_me_material_layout(&mut meshes, card, outfit, role, Some(&resolve.property));
            let assignment=if role.contains("acc") {accessory_assignment(game_root,zip_path.map(|p|p.as_path()),&entry)} else {None};
            push_meshes(
                &mut parts,
                &mut session_parts,
                out_dir,
                game_root,
                role,
                meshes,
                Some(resolve.slot),
                Some(resolve.category_no),
                Some(resolve.mod_id.clone()),
                Some(resolve.property.clone()),
                Some(display),
                body_skel.as_ref(),
                head_full_skel.as_ref().or(head_skel.as_ref()),
                pk.as_deref(),
                tint,
                &mut seen_meshes,
                part_skel.as_ref(),
                acc_local.as_ref(),
                Some(&card.me_renderer_off),
                        Some(&card.me_tex),
                Some(&card.me_color),
                Some(&card.me_shader),
                Some(&card.me_float),
                outfit,
                None,
                assignment.as_ref(), None, Some(&mut push_batch),
            )?;
        }
        profile_tick("resolves (hair/acc KKEx)", t_res);
        // Hair slots from ChaFileHair.parts even if UAR skipped them.
        let t_hair = Instant::now();
        for (i, &hid) in card.hair_ids.iter().enumerate() {
            check_preempted()?; // a background warm gives way to the card the user opens
            // Id 0 is a real vanilla hairstyle in every hair category (back hair 0 is the default long hair of many
            // cards); empty slots are "なし" catalog entries, which is_dummy_part skips below.
            let cat = 101 + i as i32;
            if std::env::var("OK_DIAG").is_ok() {
                for r in card.resolves.iter().filter(|r| (100..=110).contains(&r.category_no)) {
                    eprintln!(
                        "ok-extract: hairresolve cat={} slot={} local={} guid={} name={} prop={}",
                        r.category_no, r.slot, r.local_slot, r.mod_id, r.name, r.property
                    );
                }
            }
            if parts.iter().any(|p| p.slot == Some(hid) && p.category_no == Some(cat)) {
                continue;
            }
            let resolve = card.resolves.iter().find(|r| {
                r.names_card_id(hid)
                    && (r.category_no == cat || (101..=104).contains(&r.category_no))
            });
            let (guid, zip_path, property, display) = if let Some(r) = resolve {
                (
                    r.mod_id.clone(),
                    guid_path(&index, &r.mod_id).cloned(),
                    r.property.clone(),
                    r.name.clone(),
                )
            } else {
                (String::new(), None, format!("ChaFileHair.parts[{i}]"), String::new())
            };
            // The slot to ask the catalogue for is the resolve's own, not the id the card stores: a
            // `<migrationInfo>` moves the slot as well as the GUID (`enimaroah.TwilekHead:990` ->
            // `yamadamod.nohairB:500`), so asking `nohairB` for 990 answers nothing and the slot reads as "absent",
            // which sends the open to the game's default hair and draws it (2026-12-17).
            let (ask_slot, ask_local) = resolve.map_or((hid, hid), |r| (r.slot, r.local_slot));
            let entry = lookup_entry(
                &vanilla,
                &mut zip_lists,
                zip_path.as_deref(),
                &guid,
                cat,
                ask_slot,
                ask_local,
            );
            if std::env::var("OK_DIAG").is_ok() {
                eprintln!(
                    "ok-extract: hair id={hid} cat={cat} resolve={:?} entry={:?}",
                    resolve.map(|r| (&r.mod_id, &r.name, &r.property, r.slot, r.local_slot, r.category_no)),
                    entry.as_ref().map(|e| (&e.name, &e.main_data, e.category_no))
                );
            }
            // A hairstyle the list cannot answer is not a bald head in the game: `ChaControl.LoadCharaFbxDataAsync`
            // (kk_decomp `Assembly-CSharp/ChaControl.cs:8649`) falls back to the slot's default id, then to 0, and
            // **draws** it -- `ChangeHairAsync:7000` passes `defId = {0, 1, 0, 0, 0}`, so the front hair's default is
            // 1 and every other slot's is 0. A card whose hair mod is not installed wears the game's default hair
            // (`cf_hair_idol_b_*`), which is what B 線 photographed; we left it bald (2026-12-04).
            let fallback = entry.is_none().then(|| {
                let default_id = if cat == 102 { 1 } else { 0 };
                let hit = vanilla.get_slot(cat, default_id, default_id).cloned()
                    .filter(|e| e.category_no == cat)
                    .or_else(|| vanilla.get_slot(cat, 0, 0).cloned().filter(|e| e.category_no == cat));
                if hit.is_some() {
                    eprintln!("ok-extract: hair slot {hid} cat {cat} not in catalog: the game's default id \
                        {default_id} is drawn instead (ChaControl defId)");
                }
                hit
            }).flatten();
            let had_entry = entry.is_some();
            let Some(entry) = entry.or(fallback) else {
                // Reported, not only printed: stderr does not reach the game's log, and a hairstyle that is simply not
                // there has to say so (outfit_gaps.rs `report_empty_slot`).
                crate::outfit_gaps::report_empty_slot(outfit, "hair", cat, hid, &guid, "", "no catalogue entry for it");
                eprintln!("ok-extract: hair slot {hid} cat {cat} not in catalog");
                continue;
            };
            if !had_entry {
                // The mod is still missing even though something is drawn: the player has to be told which one.
                crate::outfit_gaps::report_empty_slot(outfit, "hair", cat, hid, &guid, "",
                    &format!("no catalogue entry for it; the game's default hair ({}) is drawn instead", entry.id));
            }
            if is_dummy_part(&entry.main_data, Some(&entry.name))
                || is_dummy_part("", Some(&display))
            {
                eprintln!("ok-extract: skip dummy hair id={hid} cat={cat} {display}");
                continue;
            }
            let role = role_for_category(cat, &property);
            let (mut meshes, part_skel) = meshes_for_entry_shake(
                game_root, zip_path.as_deref(), &entry, !card.hair_parts[i].no_shake);
            set_selected_hair_gloss(&mut meshes, selected_hair_gloss.as_ref().map(|g|g.0.as_slice()), parsed_card.as_ref());
            set_hair_part_materials(&mut meshes,&card.hair_parts[i]);
            apply_me_material_layout(&mut meshes, card, outfit, role, Some(&property));
            // Both names, never one standing in for the other. `display` is the sideloader resolve's name --
            // the hair the card ASKED for -- while `entry` is what was actually drawn, which differs whenever
            // the mod is absent and `:1916`'s ChaControl fallback put the game's default id here instead.
            // Printing only `display` made this line name an asset that was never drawn, and it read as
            // perfectly reasonable because "the hair the card wants" is exactly the name a reader expects.
            // Swapping it for `entry.name` would only change which way it lies; two fields make it askable.
            // `name` keeps its old meaning (the part's name downstream at `push_meshes`): this is a log fix,
            // not a behaviour change.
            let asked = if display.is_empty() { "-".to_owned() } else { display.clone() };
            let name = if display.is_empty() { entry.name.clone() } else { display };
            eprintln!(
                "ok-extract: extra hair id={hid} cat={cat} meshes={} drawn={} asked={asked} fallback={}",
                meshes.len(), entry.name, !had_entry
            );
            push_meshes(
                &mut parts,
                &mut session_parts,
                out_dir,
                game_root,
                role,
                meshes,
                Some(hid),
                Some(cat),
                if guid.is_empty() { None } else { Some(guid) },
                Some(property),
                Some(name),
                body_skel.as_ref(),
                head_full_skel.as_ref().or(head_skel.as_ref()),
                Some("cf_J_FaceUp_ty"),
                Some(hair_cols_for(card, cat)),
                &mut seen_meshes,
                part_skel.as_ref(),
                None,
                Some(&card.me_renderer_off),
                        Some(&card.me_tex),
                Some(&card.me_color),
                Some(&card.me_shader),
                Some(&card.me_float),
                outfit,
                None,
                None, None, Some(&mut push_batch),
            )?;
        }
        profile_tick("hair slots", t_hair);
        // Accessories from ChaFileAccessory.parts (slots with no KKEx entry, e.g. necklaces).
        let t_acc = Instant::now();
        for (slot_i, a) in card.accessory.iter().enumerate() {
            check_preempted()?; // a background warm gives way to the card the user opens
            // ChaFileAccessory uses category 120 for an empty slot. Zero is
            // also a valid item id in other categories (e.g. stock glasses).
            if a.type_id == 120 || !is_mesh_category(a.type_id) {
                continue;
            }
            let role = role_for_category(a.type_id, "");
            if role.starts_with("clothes") {
                continue;
            }
            // ChangeAccessory only instantiates accessory categories; a slot
            // saved with another type shows nothing in the game.
            if !role.starts_with("acc") {
                eprintln!("ok-extract: accessory[{slot_i}] cat={} id={} is not an accessory category; skipped", a.type_id, a.id);
                continue;
            }
            // Skip only the slots the resolve pass already emitted; dedup by
            // (category,id) would drop a second slot sharing the same item id.
            if acc_slots_done.contains(&slot_i) || crate::studio_status::accessory_hidden(slot_i) {
                continue;
            }
            // ChaFileAccessory.parts stores the card's local id. Slots with a
            // KKEx resolve are added by the `card.resolves` pass above; what is
            // left here has no mod resolve, so the id is a *vanilla* item. A mod
            // catalog entry sharing the same (category, id) must not shadow it
            // (e.g. cat124 id14 is the vanilla `p_acs_neck_star`, not a mod item
            // that happens to also use id 14).
            let entry = vanilla
                .get(a.type_id, a.id)
                .cloned()
                .or_else(|| mod_catalog.get(a.type_id, a.id).cloned().map(crate::accessory_extract::by_number));
            let Some(entry) = entry else {
                crate::outfit_gaps::report_empty_slot(outfit, &role, a.type_id, a.id, "", "", "no catalogue entry for it");
                eprintln!(
                    "ok-extract: accessory[{slot_i}] cat={} id={} not in catalog",
                    a.type_id, a.id
                );
                continue;
            };
            if is_dummy_part(&entry.main_data, Some(&entry.name)) {
                continue;
            }
            let source=crate::accessory_extract::Source {zip:entry.extra.get("__zip").map(PathBuf::from),
                guid:None,category:a.type_id,id:a.id,property:format!("outfit{outfit}.accessory{slot_i}"),
                display:entry.name.clone(),entry,missing_entry:false};
            crate::accessory_extract::emit(game_root,card,outfit,&source,&context,out_dir,&mut parts,&mut session_parts,&mut seen_meshes,Some(&mut push_batch))?;
        }
        profile_tick("accessories", t_acc);
        }
        // Clothes from ChaFileClothes.parts (per outfit).
        // Sideloader's UniversalAutoResolver.ResolveStructure identifies an item
        // by (GUID, original Slot) from the per-outfit ResolveInfo whose
        // Property == "outfitN.ChaFileClothes.<Name>" (StructReference
        // ChaFileClothesGenerator). The id stored in the card is a resolved
        // LocalSlot that goes stale when the mod updates, so the ResolveInfo is
        // the authority. Only fall back to the card id for vanilla items.
        let t_clo = Instant::now();
        let dressed = !crate::looks::only(); // her head and body only (looks.rs)
        let over = |key: &str| dressed.then(|| over_layer_mask_png(game_root, card, &vanilla, &mod_catalog, &index, outfit, key)).flatten();
        let (bra_over_mask, inner_over_mask) = (over("OverBraMask"), over("OverInnerMask"));
        let mut top_type = 0;
        let mut top_not_bra = false;
        let mut not_bot = false;
        let mut sub_not_bra = [None; 2];
        let mut hide_shorts_bot = false;
        let mut bottom_present = false;
        let mut not_shorts = false;
        let mut clothes_state_present = [false; 9];
        let mut top_prefab_world = crate::pose::ident();
        for (kind, &cid) in card.clothes_ids.iter().enumerate() {
            check_preempted()?; // a background warm gives way to the card the user opens
            if kind >= CLOTHES_PROP.len() || !dressed {
                break;
            }
            // 105..=111 for parts[0..6]; both shoe slots are category 112.
            let cat = if kind < 7 { 105 + kind as i32 } else { 112 };
            // **Every kind prints its stored id here, before any test can drop it.** The
            // `clothes kind=` line further down prints only when that kind produced meshes, so
            // its *absence* says nothing: a kind the card never wore, a row this installation
            // has no catalogue entry for, a kind hidden by the clothes state, a dummy part and
            // an archive that yielded no mesh all look the same there -- and that is the shape
            // where a silence gets read as "this card has no such garment". 2026-12-05: reading
            // the Sex column's denominator (cat 105/107, 68/91 vanilla tops refuse a male)
            // needed the one thing that line could not give, **which id the card stores**, and
            // c12's missing `kind=0` row could not answer it either way.
            let picked = selected_clothes.as_ref()
                .and_then(|slots| slots.get(kind))
                .and_then(|slot| slot.as_ref());
            crate::profile::line(format!(
                "ok-extract: card clothes slot kind={kind} cat={cat} card_id={cid} picked={}",
                picked.map_or_else(
                    || "-".to_owned(),
                    |(e, _, _)| format!("id={} name={}", e.id, e.name),
                )
            ));
            // **衣服那一类的未装 mod 也要进 `missing`。** 上面 `:2239` 那个 push 只走到配件／头发／
            // 头部那条回圈；衣服走的是 `select_card_clothes` 另一条路 ⇒ **卡点名的衣服 mod 没装时，
            // 清单上一个字都没有**。2026-12-15 量到的样子：九张 KK 卡的 `missing` 23 条全是头发／
            // 配件／头部，而它们的 `cat=110 id=2` 其实是 `[Frostation] Skin Tight Suit Pack` 没装
            // （log 的 `missing mod part` 说得很清楚），**那个名字却不在 `missing` 里**。
            // ⇒ **一个说不全的清单比没有清单更危险**：没有清单，人会自己去查；有清单，人会相信它。
            // 只补这一件（未装的衣服 mod 进 `missing`），不动 `missing` 的其他语义。
            if let Some(name) = crate::accessories::CLOTHES_PROP.get(kind) {
                let prop = format!("outfit{outfit}.ChaFileClothes.{name}");
                if let Some(r) = card.resolves.iter().find(|r| r.property == prop) {
                    if !r.mod_id.is_empty() && guid_path(&index, &r.mod_id).is_none()
                        && !manifest.missing.contains(&r.mod_id) {
                        manifest.missing.push(r.mod_id.clone());
                    }
                }
            }
            let active_shoe_kind = if manifest.shoes_type == 0 || card.clothes_ids.len() <= 8 { 7 } else { 8 };
            let Some((entry, guid, zip_path)) = picked.cloned() else {
                // Shoes the card wears and this open could not place (their mod is not installed): she still wears
                // shoes, of a name nobody knows. Said here, because this is the answer: looking again after the open
                // is what read the whole mods tree (`mmdd::populate_session_shoe_meta`, 2026-12-22).
                if kind == active_shoe_kind {
                    active_shoe_meta = crate::mmdd::unplaced_shoe_meta(card, outfit, kind);
                }
                continue;
            };
            if !is_dummy_part(&entry.main_data, Some(&entry.name)) {
                clothes_state_present[kind] = true;
            }
            if kind == active_shoe_kind && !is_dummy_part(&entry.main_data, Some(&entry.name)) {
                active_shoe_meta = Some((
                    entry.name.clone(),
                    entry.main_data.clone(),
                    guid.clone(),
                ));
            }
            if kind == 0 {
                top_type = entry.info("Kind").parse().unwrap_or(0);
                top_not_bra = entry.info("NotBra").trim() == "1";
                not_bot = entry.info("Coordinate").trim() == "2";
            } else if kind == 1 {
                let listed = entry.info("HideShorts");
                hide_shorts_bot = if listed.is_empty() {
                    [2, 3, 9, 16, 22, 25, 28, 29, 30, 32, 34, 35, 45].contains(&cid)
                } else {
                    listed.trim() == "1"
                };
            } else if kind == 2 {
                not_shorts = entry.info("Coordinate").trim() == "2";
            }
            if !crate::unity::clothes_kind_visible(kind, &manifest.clothes_states, manifest.shoes_type) {
                continue;
            }
            if is_dummy_part(&entry.main_data, Some(&entry.name)) {
                continue;
            }
            if kind == 1 && not_bot {
                continue;
            }
            let zip = entry
                .extra
                .get("__zip")
                .map(PathBuf::from)
                .or_else(|| zip_path.clone());
            let t_part = Instant::now();
            let (mut meshes, mut part_skel) = meshes_for_entry(game_root, zip.as_deref(), &entry);
            profile_tick("clothes meshes_for_entry", t_part);
            if !meshes.is_empty() {
                let t_part = Instant::now();
                apply_clothes_options(game_root, zip.as_deref(), &entry, card, kind, &mut meshes, part_skel.as_mut());
                profile_tick("clothes options", t_part);
            }
            if kind == 0 { top_prefab_world = part_skel.as_ref().map_or_else(crate::pose::ident, |s| s.root_world()); }
            if meshes.is_empty() {
                continue;
            }
            if kind == 1 {
                bottom_present = true;
            }
            resolve_material_alpha_masks(game_root, &mut meshes);
            eprintln!(
                "ok-extract: clothes kind={kind} cat={cat} id={cid} meshes={} entry={}",
                meshes.len(),
                entry.name
            );
            let cols = card
                .clothes_colors
                .get(kind)
                .copied()
                .unwrap_or([[1.0, 1.0, 1.0, 1.0]; 4]);
            let t_part = Instant::now();
            let pats = build_clothes_patterns(
                game_root,
                &vanilla,
                &mod_catalog,
                card,
                &guid_index,
                kind,
                0,
                &head_texs,
                &body_texs,
                outfit,
            );
            profile_tick("clothes patterns", t_part);
            check_preempted()?; // a background warm gives way to the card the user opens
            // ChaControl.CreateClothesTexture + ChangeCustomClothes: up to 3
            // create RTs (MainTex / MainTex02 / MainTex03) assigned to
            // rendNormal01 / rendNormal02 / rendNormal03.
            let t_part = Instant::now();
            let cmp = accessory_bundle_bytes(game_root, zip.as_deref(), &entry)
                .and_then(|b| {
                    let cbs_defs = crate::unity::clothes_blend_shape_defs(&b, &entry.main_data);
                    if !cbs_defs.is_empty() {
                        crate::card_plugins::apply_clothes_blend_shapes(
                            &mut meshes,
                            &cbs_defs,
                            card,
                            outfit,
                            cat,
                            if kind == 8 { 1 } else { 0 },
                        );
                    }
                    note_copy_body_targets(&mut copy_body_targets, &meshes, &format!("outfit{outfit}.clothes{kind}"),
                        &crate::unity::copy_body_material_targets(&b, &entry.main_data));
                    crate::unity::clothes_renderer_map(&b, &entry.main_data)
                });
            profile_tick("clothes renderer map", t_part);
            let t_part = Instant::now();
            let (baked, used_mask) = bake_clothes_create_memo(game_root, card, outfit, &format!("main{kind}"), zip.as_deref(),
                &entry, cols, &pats, &head_texs, &body_texs);
            if baked[0].is_none() && std::env::var("OK_DIAG").is_ok() {
                eprintln!(
                    "ok-extract: clothes no list MainTex cat={cat} id={cid} mt='{}' zip={:?}",
                    entry.info("MainTex"),
                    entry.extra.get("__zip")
                );
            }
            profile_tick("clothes bake create", t_part);
            check_preempted()?; // a background warm gives way to the card the user opens
            let t_part = Instant::now();
            let baked_meshes = apply_clothes_create_textures(&mut meshes, cmp.as_ref(), &baked);
            profile_tick("clothes apply create", t_part);
            let t_part = Instant::now();
            finalize_clothes_texture(&mut meshes, &baked_meshes);
            profile_tick("clothes finalize", t_part);
            let t_part = Instant::now();
            apply_clothes_emblems(game_root, &vanilla, &mod_catalog, card, &guid_index, kind, &mut meshes, &head_texs, &body_texs);
            profile_tick("clothes emblems", t_part);
            apply_clothes_overlay(card,outfit,["ct_clothesTop","ct_clothesBot","ct_bra","ct_shorts","ct_gloves","ct_panst","ct_socks","ct_shoes_inner","ct_shoes_outer"][kind],&mut meshes,cmp.as_ref(),&baked);
            if std::env::var("OK_CLOTHDIAG").is_ok() {
                for m in &meshes {
                    if let Some(png) = m.texture_png.as_deref() {
                        let slot = cmp
                            .as_ref()
                            .and_then(|mp| clothes_create_slot(&m.renderer_ids, mp))
                            .unwrap_or(0);
                        eprintln!(
                            "ok-extract: CLOTHDIAG kind={kind} cat={cat} mesh={} slot={slot} used={} col0={:?} mean={:?}",
                            m.name,
                            used_mask,
                            cols[0],
                            png_mean(png)
                        );
                    }
                }
            }
            let role = role_for_category(cat, "");
            let t_part = Instant::now();
            // ChaControl loads top/bottom with copyDynamicBone=true: the prefab
            // components retarget their roots onto aaWeightsBody before skinning.
            {
                if let (Some(part), Some(body), Some((bytes,source_zip))) = (
                    part_skel.as_ref(), body_skel.as_mut(),
                    accessory_bundle_source(game_root, zip.as_deref(), &entry),
                ) {
                    let parsed = crate::unity::parse_bundle_cached(bytes);
                    parsed.configure_game_references_from_zip(game_root,source_zip.as_deref());
                    clothes_dynamics.extend(crate::dbone::implant::shared_clothes(&parsed, part, body,
                        game_root, clothes_load_settings(&format!("outfit{outfit}.clothes{kind}")).1, None, kind<=1));
                }
            }
            profile_tick("clothes dynamics", t_part);
            let clothes_prop = format!("outfit{outfit}.clothes{kind}");
            apply_me_material_layout(&mut meshes, card, outfit, role, Some(&clothes_prop));
            let t_part = Instant::now();
            push_meshes(
                &mut parts,
                &mut session_parts,
                out_dir,
                game_root,
                role,
                meshes,
                Some(cid),
                Some(cat),
                if guid.is_empty() { None } else { Some(guid) },
                Some(format!("outfit{outfit}.clothes{kind}")),
                Some(entry.name.clone()),
                body_skel.as_ref(),
                head_skel.as_ref(),
                None,
                if used_mask {
                    None
                } else {
                    Some([cols[0]; 3])
                },
                &mut seen_meshes,
                part_skel.as_ref(),
                None,
                Some(&card.me_renderer_off),
                        Some(&card.me_tex),
                Some(&card.me_color),
                Some(&card.me_shader),
                Some(&card.me_float),
                outfit,
                if kind == 2 {
                    let (scale, offset) = if entry.info("Coordinate") == "2" { (2.0, -1.0) } else { (1.0, 0.0) };
                    bra_over_mask.as_deref().map(|mask| (mask, scale, offset))
                } else { None },
                None, None, Some(&mut push_batch),
            )?;
            profile_tick("clothes push", t_part);
        }
        profile_tick("clothes", t_clo);
        // Sub-clothes: ChaFileClothes.subPartsId (ChaFileDefine.ClothesSubKind
        // partsA/B/C). ChaControl.ChangeClothesTopPartsNoAsync loads them only
        // when the top exists (Kind 1 or 2), at category
        // `(top.Kind == 1 ? 200 : 210) + kind`, parented under ct_clothesTop and
        // skinned to the body. Try jacket (210+kind) then sailor (200+kind).
        let t_sub = Instant::now();
        {
            // ChaControl.ChangeClothesTopPartsAsync picks category
            // `(1 == topType ? 200 : 210) + kind` from the top's list Kind.
            // The top's Kind selects the subpart list even when the saved ID
            // is zero. ID 0 is a real vanilla item (e.g. jacket subpart A),
            // not an absent-part sentinel. Resolved mod entries below retain
            // their explicit category and take precedence.
            for kind in 0..if dressed { 3usize } else { 0 } {
                check_preempted()?; // a background warm gives way to the card the user opens
                if manifest.clothes_states[0] == 3 {
                    continue;
                }
                let sid = card.sub_parts_id.get(kind).copied().unwrap_or(0);
                // Sailor sub-clothes are categories 200/201/202 and jackets
                // 210/211/212. `ChaControl.ChangeClothesTopPartsAsync` selects
                // `(1 == topType ? 200 : 210) + kind`; Sideloader records which
                // one is equipped via the ResolveInfo Property name
                // ("ClothesSailorSubX" / "ClothesJacketSubX"), which also pins
                // the item to (GUID, original Slot) so a stale card id does not
                // load the wrong mod.
                let Some((cat, entry, guid, zip_path)) = selected_top_subparts.as_ref()
                    .and_then(|sub| sub.get(kind))
                    .and_then(|choice| choice.as_ref()).cloned() else {
                    continue;
                };
                if is_dummy_part(&entry.main_data, Some(&entry.name)) {
                    continue;
                }
                if kind < 2 {
                    sub_not_bra[kind] = Some(entry.info("NotBra").trim() == "1");
                }
                let zip = entry
                    .extra
                    .get("__zip")
                    .map(PathBuf::from)
                    .or_else(|| zip_path.clone());
                let (mut meshes, part_skel) =
                    meshes_for_entry(game_root, zip.as_deref(), &entry);
                if meshes.is_empty() {
                    continue;
                }
                resolve_material_alpha_masks(game_root, &mut meshes);
                eprintln!(
                    "ok-extract: subclothes kind={kind} cat={cat} id={sid} meshes={} entry={} ab={} data={}",
                    meshes.len(),
                    entry.name, entry.main_ab, entry.main_data
                );
                // ChaControl.ChangeCustomClothes(false, kind, ...) reads the
                // *top* part's colors for every sub kind, and sub-kind C
                // (`!main && 2 == kind`) takes `_Color` from `colorInfo[3]`
                // instead of `colorInfo[0]`.
                let top_cols = card
                    .clothes_colors
                    .first()
                    .copied()
                    .unwrap_or([[1.0, 1.0, 1.0, 1.0]; 4]);
                let ch0 = if kind == 2 { 3 } else { 0 };
                let mut cols = [[1.0f32; 4]; 4];
                cols[0] = top_cols[ch0];
                cols[1] = top_cols[1];
                cols[2] = top_cols[2];
                let pats = build_clothes_patterns(
                    game_root,
                    &vanilla,
                    &mod_catalog,
                    card,
                    &guid_index,
                    0,
                    ch0,
                    &head_texs,
                    &body_texs,
                    outfit,
                );
                let cmp = accessory_bundle_bytes(game_root, zip.as_deref(), &entry)
                    .and_then(|b| {
                    let cbs_defs = crate::unity::clothes_blend_shape_defs(&b, &entry.main_data);
                    if !cbs_defs.is_empty() {
                        crate::card_plugins::apply_clothes_blend_shapes(
                            &mut meshes,
                            &cbs_defs,
                            card,
                            outfit,
                            cat,
                            if kind == 8 { 1 } else { 0 },
                        );
                    }
                    note_copy_body_targets(&mut copy_body_targets, &meshes, &format!("outfit{outfit}.clothesTopParts{kind}"),
                        &crate::unity::copy_body_material_targets(&b, &entry.main_data));
                    crate::unity::clothes_renderer_map(&b, &entry.main_data)
                });
                let (baked, used_mask) = bake_clothes_create_memo(game_root, card, outfit, &format!("sub{kind}"), zip.as_deref(),
                    &entry, cols, &pats, &head_texs, &body_texs);
                let baked_meshes = apply_clothes_create_textures(&mut meshes, cmp.as_ref(), &baked);
                finalize_clothes_texture(&mut meshes, &baked_meshes);
                #[cfg(test)]
                if let Ok(folder)=std::env::var("OK_AUDIT_SUBPART_OUTPUT") {
                    let folder=PathBuf::from(folder);std::fs::create_dir_all(&folder).unwrap();
                    let prefix=format!("outfit{outfit}_sub{kind}");
                    for (i,png) in baked.iter().enumerate() {if let Some(png)=png {std::fs::write(folder.join(format!("{prefix}_baked{i}.png")),png).unwrap();}}
                    std::fs::write(folder.join(format!("{prefix}.json")),serde_json::to_vec(&serde_json::json!({
                        "colors":cols,"top_colors":top_cols,"entry":entry.extra,
                        "map":cmp.as_ref().map(|m|format!("{m:?}")),
                        "meshes":meshes.iter().map(|m|serde_json::json!({"name":m.name,"renderer_ids":m.renderer_ids})).collect::<Vec<_>>()
                    })).unwrap()).unwrap();
                }
                apply_clothes_emblems(game_root, &vanilla, &mod_catalog, card, &guid_index, 0, &mut meshes, &head_texs, &body_texs);
                apply_clothes_overlay(card,outfit,["ct_top_parts_A","ct_top_parts_B","ct_top_parts_C"][kind],&mut meshes,cmp.as_ref(),&baked);
                let subclothes_role = role_for_category(cat, "");
                let subclothes_prop = format!("outfit{outfit}.clothesTopParts{kind}");
                apply_me_material_layout(&mut meshes, card, outfit, subclothes_role, Some(&subclothes_prop));
                let role = role_for_category(cat, "");
                // Top subparts use the same copyDynamicBone path as the top.
                if let (Some(part), Some(body), Some((bytes,source_zip))) = (
                    part_skel.as_ref(), body_skel.as_mut(),
                    accessory_bundle_source(game_root, zip.as_deref(), &entry),
                ) {
                    let parsed = crate::unity::parse_bundle_cached(bytes);
                    parsed.configure_game_references_from_zip(game_root,source_zip.as_deref());
                    clothes_dynamics.extend(crate::dbone::implant::shared_clothes(&parsed, part, body,
                        game_root, clothes_load_settings(&format!("outfit{outfit}.clothesTopParts{kind}")).1, Some(&top_prefab_world),true));
                }
                push_meshes(
                    &mut parts,
                    &mut session_parts,
                    out_dir,
                    game_root,
                    role,
                    meshes,
                    Some(sid),
                    Some(cat),
                    if guid.is_empty() { None } else { Some(guid) },
                    Some(format!("outfit{outfit}.clothesTopParts{kind}")),
                    Some(entry.name.clone()),
                    body_skel.as_ref(),
                    head_skel.as_ref(),
                    None,
                    if used_mask {
                        None
                    } else {
                        Some([cols[0]; 3])
                    },
                    &mut seen_meshes,
                    part_skel.as_ref(),
                    Some(&top_prefab_world),
                    Some(&card.me_renderer_off),
                        Some(&card.me_tex),
                    Some(&card.me_color),
                    Some(&card.me_shader),
                    Some(&card.me_float),
                    outfit,
                    if kind == 0 { inner_over_mask.as_deref().map(|mask| (mask, 1.0, 0.0)) } else { None },
                    None, None, Some(&mut push_batch),
                )?;
            }
        }
        profile_tick("subclothes", t_sub);
        let t_batch = Instant::now();
        push_batch.flush(&mut parts, &mut session_parts, &mut seen_meshes)?;
        profile_tick("deferred meshes", t_batch);
        check_preempted()?; // a background warm gives way to the card the user opens
        // ChaControl.DrawClothes disables the bra renderer when the selected
        // top (or its sailor/jacket subparts) sets NotBra. The subpart rules
        // replace the top's value exactly as ChangeClothesTopPartsAsync does.
        let not_bra = match top_type {
            1 => sub_not_bra[0].unwrap_or(top_not_bra),
            2 if sub_not_bra.iter().any(Option::is_some) =>
                sub_not_bra.iter().any(|value| *value == Some(true)),
            _ => top_not_bra,
        };
        if not_bra {
            parts.retain(|part| part.role != "clothes_bra");
            session_parts.retain(|part| part.role != "clothes_bra");
        }
        // DrawClothes suppresses shorts if the bra occupies both coordinates,
        // or if a full worn bottom requests HideShorts. The latter uses the
        // list's HideShorts cell, falling back to vanilla botHideIds only when
        // that cell is absent.
        if not_shorts || (hide_shorts_bot && bottom_present && manifest.clothes_states[1] == 0) {
            parts.retain(|part| part.role != "clothes_shorts");
            session_parts.retain(|part| part.role != "clothes_shorts");
        }
        if !crate::state_variant_open() {
            let apply_slot_vis = crate::studio_status::current().is_none_or(|o| o.show_accessory.is_none())
                || crate::unity::explicit_requested_clothes_states().is_some();
            crate::card_plugins::apply_acc_state_sync_visibility(
                card,
                outfit,
                manifest.clothes_states,
                clothes_state_present,
                not_bot,
                not_shorts,
                apply_slot_vis,
                &mut session_parts,
            );
        }
        eprintln!("ok-extract: top_type={top_type} top_not_bra={top_not_bra} sub_not_bra={sub_not_bra:?} bra_visible={} hide_shorts_bot={hide_shorts_bot} not_shorts={not_shorts} shorts_visible={}", !not_bra, !not_shorts && !(hide_shorts_bot && bottom_present && manifest.clothes_states[1] == 0));
    }
    if parts.is_empty() && session_parts.is_empty() {
        return Err("no meshes extracted".into());
    }
    manifest.skin_color = skin_tint;
    manifest.parts = parts;
    #[cfg(test)]
    if let Ok(path)=std::env::var("OK_SOURCE_PART_MANIFEST_OUTPUT") {
        // Test-only provenance: preserve the existing emission order and card
        // property identity without exporting/reimporting geometry or textures.
        let bytes=serde_json::to_vec_pretty(&manifest).map_err(|e|e.to_string())?;
        std::fs::write(path,bytes).map_err(|e|e.to_string())?;
    }
    if let Some(dir) = out_dir {
        let manifest_path = dir.join("manifest.json");
        let json = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
        std::fs::write(&manifest_path, json).map_err(|e| e.to_string())?;
        if let Some(c) = card_path {
            let _ = std::fs::write(dir.join(".ok_stamp"), stamp_text(game_root, c, outfit));
        }
    }
    profile_tick("clothes+hair+write", t);
    let t_keys = Instant::now();
    let body_keys = crate::shape::load_keys_named(game_root, "chara/oo_base.unity3d", "cf_anmShapeBody");
    let head_keys = head_shape_keys;
    profile_tick("load shape keys (session)", t_keys);
    clear_entry_prefetch();
    profile_tick("extract_card_outfit TOTAL", t_all);
    if std::env::var_os("OK_PROFILE").is_some() {
        let (total, repeats, rows) = crate::unity::take_work_counts();
        crate::profile::line(format!("ok-extract: PROFILE from scratch {total} ({repeats} repeat)"));
        let ms = crate::unity::take_work_ms();
        // Per repeated row: the work's own time, and the most de-duplicating it could save (CARD_OPEN_PERF 第四节
        // wants this ceiling before anyone widens a memo). Summed over threads, like every other PROFILE time.
        let mut ceiling = 0.0;
        for (source, n) in rows.iter().filter(|(_, n)| *n > 1) {
            match ms.get(source) {
                Some(total) => {
                    let save = total * (*n as f64 - 1.0) / *n as f64;
                    ceiling += save;
                    crate::profile::line(format!("ok-extract: PROFILE   {n}x {source} ({total:.0}ms, at most {save:.0}ms savable)"));
                }
                None => crate::profile::line(format!("ok-extract: PROFILE   {n}x {source}")),
            }
        }
        crate::profile::line(format!("ok-extract: PROFILE repeated work at most {ceiling:.0}ms savable (summed over threads)"));
        // Where the time inside one item's own path went. Summed over items and threads, so these do not add up to a
        // wall time, and with the helper threads running they count waiting: read them at `RAYON_NUM_THREADS=1`.
        let segments = crate::unity::take_segments();
        // A child row (`item decode/parse`) is inside its parent, so it does not add to the total.
        let seg_total: f64 = segments.iter().filter(|(n, _, _)| !n.contains('/')).map(|(_, _, ms)| ms).sum();
        for (name, count, ms) in &segments {
            let share = if seg_total > 0.0 { ms / seg_total * 100.0 } else { 0.0 };
            crate::profile::line(format!("ok-extract: PROFILE   segment {name} {count}x {ms:.0}ms ({share:.0}%)"));
        }
        if !segments.is_empty() {
            crate::profile::line(format!("ok-extract: PROFILE segments {seg_total:.0}ms (summed over threads, not a wall time)"));
        }
        // With OKLIB_PROFILE too: the inside of the mesh decode, the segment an item's time turned out to be in.
        for (label, secs, n) in crate::oklib::drain_profile().into_iter().take(12) {
            crate::profile::line(format!("ok-extract: PROFILE   oklib {label} {n}x {:.0}ms", secs * 1000.0));
        }
        // How many of the textures this session carries are **exactly** a decoded payload — nothing flipped,
        // masked, tinted or composed. Only those could be handed to UE as the source's own BC blocks with no
        // decode at all, so this share is the ceiling on that idea (CARD_OPEN_PERF 第四节 asks for it first).
        let outs = crate::unity::take_payload_outs();
        let (mut carried, mut untouched) = (0u32, 0u32);
        let mut formats: std::collections::BTreeMap<String, u32> = std::collections::BTreeMap::new();
        for part in &session_parts {
            let own = [&part.png, &part.alpha_mask, &part.hair_gloss, &part.detail_mask, &part.line_mask,
                &part.normal_map, &part.normal_detail, &part.normal_mask, &part.overtex_png, &part.overtex2_png];
            for bytes in own.into_iter().flatten().chain(part.shader_textures.values()) {
                carried += 1;
                if let Some(format) = outs.get(&crate::unity::texture_hash(bytes)) {
                    untouched += 1;
                    *formats.entry(format.clone()).or_insert(0) += 1;
                }
            }
        }
        crate::profile::line(format!("ok-extract: PROFILE passthrough {untouched}/{carried} session textures are an undecoded payload, by source format {formats:?}"));
        // What `gamefs::read` copied out of the library index and the card's pack: every read hands back an owned
        // Vec, so this is memcpy on top of the work done with the bytes.
        let (read_bytes, read_calls) = crate::unity::take_read_bytes();
        crate::profile::line(format!("ok-extract: PROFILE copied out of the sources {:.1} MiB in {read_calls} reads", read_bytes as f64 / (1 << 20) as f64));
    }
    for (name, s) in stages.map(crate::appearance::timings::Capture::finish).unwrap_or_default() {
        eprintln!("ok-extract: STAGE {name:28} {:8.1}ms x{} max {:.1}ms", s.total_ms, s.calls, s.max_ms);
    }
    crate::profile::dump_spots();
    if crate::state_variant_open() { return Err(crate::STATE_VARIANT_READ.into()); }
    let _assembly = crate::profile::spot("session assembly");
    let (shape_body, shape_face, sex, type_bone, nip, abm) = parsed_card
        .as_ref()
        .map(|c| {
            (
                c.unpushed_body.clone().unwrap_or_else(|| c.shape_body.clone()),
                c.shape_face.clone(),
                c.sex,
                c.type_bone,
                c.nip_stand_rate,
                c.abm.clone(),
            )
        })
        .unwrap_or_else(|| (Vec::new(), Vec::new(), 0, 0, 0.0, Vec::new()));
    let pushup = parsed_card.as_ref().and_then(|c| c.pushup);
    let sexfaces_installed = [
        "BepInEx/plugins/KKS_SexFaces.dll",
        "BepInEx/plugins/KK_SexFaces.dll",
    ]
    .iter()
    .any(|p| game_root.join(p).ok_is_file());
    if let Some((_, sampling)) = selected_hair_gloss.as_ref() {
        // ChaControl.LoadHairGlossMask selects one Texture2D for the card;
        // HairAccessoryCustomizer can attach the same asset to mod hair.
        // Preserve that asset's sampler and mip policy for every part that
        // actually received it, independent of renderer/card names.
        for part in &mut session_parts {
            if part.hair_gloss.is_some() {
                part.runtime_textures.insert("_HairGloss".into(), [
                    sampling.filter, sampling.wrap_u, sampling.wrap_v,
                    i32::from(sampling.srgb), i32::from(sampling.mip_count > 1),
                ]);
            }
        }
    }
    for part in &mut session_parts {
        let display_key = part.name.to_ascii_lowercase();
        let key = head_fbs_sources.get(&display_key).unwrap_or(&display_key);
        if part.role == "head" {
            // ChaControl.UpdateVisible selects tears independently of eye
            // patterns; default tearsLv=0 hides all three referenced objects.
            // Retain their FBS data while keeping the preview draw state.
            if let Some(source) = head_meshes.iter().find(|mesh| mesh.name.eq_ignore_ascii_case(key)) {
                // ChaReference resolves GameObjects, not the Mesh asset name.
                // A mod can rename the asset without changing its tear object.
                if is_hidden_head_reference(source) {
                    // An OK Studio state shows the tears object of its level (ChaControl.ChangeTearsLv); otherwise
                    // the hidden references stay hidden.
                    let tears = source.renderer_names.iter().map(String::as_str).chain(std::iter::once(source.name.as_str())).find_map(crate::studio_status::tears_size);
                    part.render_visible = match (tears, crate::studio_status::current().and_then(|o| o.tears_lv)) {
                        (Some(size), Some(level)) => size == level,
                        _ => false,
                    };
                }
                // The OK Studio eye set hides n_eyebase / n_hitomi and shows its gag eye.
                if let Some(set) = crate::studio_status::current().and_then(|o| o.eyes_ptn).and_then(|p| crate::eye_set::eye_set(game_root, p)) {
                    for name in source.renderer_names.iter().map(String::as_str).chain(std::iter::once(source.name.as_str())) {
                        match crate::eye_set::part_shown(&set, name) {
                            Some(false) => { part.render_visible = false; crate::oklib::note_hidden("studio_eye_set", &part.name); break; }
                            Some(true) => { part.render_visible = true; break; }
                            None => {}
                        }
                    }
                }
                // ChaReference resolves the actual head GameObject, rather than
                // treating every mesh with canine in its name as double teeth.
                if is_double_tooth_reference(source) {
                    part.render_visible = parsed_card.as_ref().is_some_and(|card| card.double_tooth);
                    eprintln!("ok-extract: doubleTooth name={} visible={}", part.name, part.render_visible);
                }
            }
        }
        if let Some((target_index, patterns)) = head_mouth_patterns.get(key) {
            part.mouth_patterns = patterns.clone();
            if sexfaces_installed {
                let raw_x = head_meshes.iter()
                    .find(|m| m.name.eq_ignore_ascii_case(&part.name))
                    .map(|m| m.positions.iter().map(|p| p[0]).collect::<Vec<_>>());
                apply_sexfaces_mouth_extensions(part, *target_index, raw_x.as_deref());
            }
        }
        if part.role.contains("head") || part.role.contains("face") {
            part.eye_patterns=head_eye_patterns.get(key).map(|(_,p)|p.clone()).unwrap_or_default();
            part.eyebrow_patterns=head_eyebrow_patterns.get(key).map(|(_,p)|p.clone()).unwrap_or_default();
            let eyes=f32::from_bits(EYES_OPEN_MAX_BITS.load(std::sync::atomic::Ordering::Relaxed));
            let brow=f32::from_bits(EYEBROW_OPEN_MAX_BITS.load(std::sync::atomic::Ordering::Relaxed));
            part.face_default_rates=[eyes,brow];
            part.face_runtime_settings=head_face_settings;
            if let Some(settings)=head_eye_materials.get(key) {
                if let Some(raw)=head_meshes.iter().find(|mesh|mesh.name.eq_ignore_ascii_case(key)) {
                    let mut runtime=crate::eye_gaze::IrisRuntime {settings:*settings,raw_uvs:raw.uvs.clone()};
                    if let Some(card)=parsed_card.as_ref() {
                        runtime.place([card.pupil_x,card.pupil_y,card.pupil_width,card.pupil_height]);
                        // The four card-driven slots next to the card values they come from, and next to
                        // the original's own constants for the same chain, under `OK_IRISUV`.
                        //
                        // It earned its place by killing a candidate: another line measured our iris
                        // landing ~0.71 gaze units high, and the KK decomp's
                        // `EyeLookMaterialControll.cs:115-116` sets `offset = (+-0.2, -0.2)`, which looks
                        // like a constant we are missing. It is not: `:SetEyeTexOffsetY` is
                        // `offset.y = value`, so those two lines are an INITIAL value that
                        // `ChaControl.ChangeSettingEyePosY` overwrites -- and that method is
                        // `Mathf.Lerp(-0.5f, 0.5f, fileFace.pupilY)`, i.e. `:3137` below character for
                        // character (`:3943`/`SetEyeTexOffsetX` likewise, including the `*= -1` for the
                        // right eye). Printing the original's constants in the same line is what makes
                        // that checkable without reading the decomp again: the waits, limits and power
                        // here all match `:101-114` as well (2026-12-12).
                        if std::env::var("OK_IRISUV").is_ok() {
                            crate::profile::line(format!(
                                "ok-extract: IRISUV {key} right={} pupil=(x {:.6}, y {:.6}, w {:.6}, h {:.6}) \
                                 s10={:.6} s11={:.6} s12={:.6} s13={:.6} \
                                 orig_offset=(x {:+.1}, y -0.2) waits=(in {:.1}, out {:.1}, up {:.1}, down {:.1}) \
                                 power={:.6} limits=(in {:.1}, out {:.1}, up {:.1}, down {:.1})",
                                settings[0]==1.,
                                card.pupil_x, card.pupil_y, card.pupil_width, card.pupil_height,
                                runtime.settings[10], runtime.settings[11],
                                runtime.settings[12], runtime.settings[13],
                                if settings[0]==1. {0.2} else {-0.2},
                                settings[1], settings[2], settings[3], settings[4],
                                settings[9], settings[5], settings[6], settings[7], settings[8]));
                        }
                    }
                    runtime.apply(&mut part.uvs,0.,0.);
                    if let Some(card)=parsed_card.as_ref() {
                        part.eye_draw=source_eye_draw(game_root,&vanilla,&mod_catalog,card,raw,&guid_index);
                        if let Some(draw)=part.eye_draw.as_mut() {
                            // **The ST the iris and both highlight overlays are baked with.** The reference
                            // machine reports one ST shared by `_MainTex`, `_overtex1` and `_overtex2`
                            // (1.0561, 1.1361, -0.0318, -0.0066 on c08), and no `ChaControl` line sets a
                            // per-texture ST, so that value comes off the material. Here the same `st()`
                            // goes into the dynamic UV for all three, and `main_tex_st` is then identity --
                            // so this line is what says whether our ST equals theirs (2026-12-12).
                            crate::profile::line(format!(
                                "ok-extract: IRISST part={key} st={:?} settings={:?} settings10_13={:?}",
                                runtime.st(0.,0.), runtime.settings,
                                [runtime.settings[10],runtime.settings[11],runtime.settings[12],runtime.settings[13]]));
                            // **這個部件的材質自己帶了哪些 `*_ST_*`**（2026-12-12）。`_overtex1_ST`／
                            // `_overtex2_ST` 在參考那一側是 (1.0561, 1.1361, -0.0318, -0.0066)，而我們
                            // 回讀是單位 —— 而那**不足以說我們沒有那個值**：`ffi.rs:2603-2606` 對任何
                            // `*_ST` 都會從 `{name}_x..w` 四個 float 組出來（預設單位），而
                            // `unity.rs:4117-4124` 對**每一個** `m_TexEnvs` 條目都呼叫
                            // `store_tex_env_transform`，所以 bundle 寫的 ST 本來就會進 `mat.floats`。
                            // ⇒ 於是「我們是單位」有兩種身分：**材質真的是單位**，或**UE 那一側沒去讀它**
                            //   （`KKPreviewActor.cpp:6844` 只在 `shader_kind == 7`／main_skin 下讀
                            //    `_overtex*_ST`，而虹膜不是）。這一行把第一種身分量掉 —— 而它是那兩者
                            //   唯一的分辨點，否則一個單位的回讀會被讀成「我們沒有算」。
                            if std::env::var("OK_IRISST_FLOATS").is_ok() {
                                let mut st: Vec<String> = part.source_material.as_ref()
                                    .map(|m| m.floats.iter().filter(|(k,_)| k.contains("_ST_"))
                                        .map(|(k,v)| format!("{k}={v}")).collect())
                                    .unwrap_or_default();
                                st.sort();
                                // **那三個固定的逐層變換**（2026-12-12）。參考那一側量到我們的高光
                                // 每一個 blob、每一個臂都高約 **9.5 列 ≈ 0.045 UV**，而加上視線的
                                // y 偏移 (+0.0503) 幾乎不動 —— 而那個「固定、與視線無關」的量，
                                // 在 `eye_gaze::apply`（`:43-49`）裡只有三個來源：
                                //   `texcoord_st[layer]` 的 `tc[3]`、`offsets[layer][1]`，
                                //   以及 `kind == 1` 那條 `rotate(uv, rotations[0] + rotations[layer+1] - **0.5**)`
                                //   —— 那個 `-0.5` 是**半圈**，而半圈會把兩軸都翻過來。
                                // ⇒ 而 `st[3]`（那個 w）在 `:48` **是被用了的**，所以「w 被丟掉」不成立；
                                //   要找的是這三個常數裡哪一個與參考那一側不同。兩邊都要看得到。
                                let d=&*draw;
                                let line=format!("IRISST-FLOATS part={key} shader={} st_floats={} [{}] \
                                    kind={} rotations={:?} main_texcoord_st={:?} \
                                    texcoord_st={:?} offsets={:?} \
                                    raw_uv_lens={:?} raw_uv_all_zero={:?} verts={}",
                                    part.source_material.as_ref().map(|m|m.shader.as_str()).unwrap_or("<none>"),
                                    st.len(), st.join(" "),
                                    d.kind, d.rotations, d.main_texcoord_st, d.texcoord_st, d.offsets,
                                    // **那兩層的 raw UV 是不是退化成一個點**（`head_body.rs:59-60`）：
                                    // 它們取自這個部件的 `uv2`／`uv3`，而**長度不符就整組換成全零**
                                    // ⇒ 那時那一層會被取樣在一個 UV 點上，而畫面上的樣子正是
                                    // 「那個亮點**沒有畫**」—— 而任何 ST 乘在一組全零上仍然是一個點，
                                    // 所以一個改 ST 的臂也動不了它。這兩個數是那個身分的分辨點。
                                    [d.raw_uvs[0].len(), d.raw_uvs[1].len()],
                                    [d.raw_uvs[0].iter().all(|uv| uv == &[0., 0.]),
                                     d.raw_uvs[1].iter().all(|uv| uv == &[0., 0.])],
                                    part.positions.len());
                                // **那兩層高光**綁的是什麼****（2026-12-12）。一個單位的 ST
                                // **不代表沒有綁貼圖**，而反過來也不代表綁了一張有內容的：
                                // 一張 1×1 的占位（PNG 約 106 bytes）在畫面上等於沒畫。
                                // ⇒ 而參考那一側若沒有那個高光 mod，它那一層是 null ⇒ **我們若畫了，
                                //   那兩側就不是同一個畫面，而「我們對」會被報成「我們差」**
                                //   —— 所以這一行印的是 **bytes 與 PNG 的 IHDR 尺寸**，不是 ST。
                                let tex=|b:&Option<Vec<u8>>|->String{match b{
                                    None=>"none".into(),
                                    Some(v)=>{let d=if v.len()>=24 {
                                        format!("{}x{}",u32::from_be_bytes([v[16],v[17],v[18],v[19]]),
                                                        u32::from_be_bytes([v[20],v[21],v[22],v[23]]))
                                    } else {"?".into()};
                                    format!("{}B/{d}",v.len())}}};
                                // **`_expression` 那一層**（2026-12-12）。`ForgeEyeProgram.inl:60`
                                // 展開是 `o0.w = max(_MainTex.a, 高光.a × _isHighLight, 表情.a × _exppower)`
                                //（`cb0[8]` ＝ offset 128 ＝ `_isHighLight`、`cb0[10]` ＝ 160 ＝ `_exppower`）。
                                // ⇒ 而兩條預設路的 `"black"` 都是 **(0,0,0,0)**（`KKRuntimeOutlineVertex.cpp:26`、
                                //   `KKPreviewActor.cpp:1250` 的 `Memzero`）⇒ **高光那一項在 T_black 下是 0**
                                // ⇒ **⇒ 所以主貼圖透明處若仍被畫出來，**唯一剩下的來源是表情那一項** ⇒ 這一行
                                //   把它量出來：那張貼圖在不在、多大。
                                let expr=part.shader_textures.get("_expression")
                                    .map(|b|{let d=if b.len()>=24 {format!("{}x{}",
                                        u32::from_be_bytes([b[16],b[17],b[18],b[19]]),
                                        u32::from_be_bytes([b[20],b[21],b[22],b[23]]))} else {"?".into()};
                                        format!("{}B/{d}",b.len())})
                                    .unwrap_or_else(||"none".into());
                                let line2=format!("IRISTEX part={key} overtex1={} overtex2={} \
                                    expression={expr} shader_tex_keys=[{}] \
                                    enabled={} slots=[{}]",
                                    tex(&d.textures[0]), tex(&d.textures[1]),
                                    {let mut k:Vec<&str>=part.shader_textures.keys().map(|s|s.as_str()).collect();
                                     k.sort();k.join(",")},
                                    d.enabled,
                                    part.source_material.as_ref().map(|m|m.tex_slots.iter()
                                        .map(|(k,_)|k.as_str()).collect::<Vec<_>>().join(","))
                                        .unwrap_or_default());
                                eprintln!("ok-extract: {line2}");
                                crate::ffi::ffi_log(1,&line2);
                                // **把這個部件的主貼圖與兩層高光寫成 PNG**（2026-12-12）。
                                // 它是對「`bake_iris` 有沒有把高光烘進 `_MainTex`」的**經驗檢驗**：
                                // `head_body.rs:1020-1021` 顯示高光只在 `head_uses_eye_draw` 為假時
                                // 才交給烘焙，而三支已知的眼睛 shader 都讓它為真 ⇒ **碼說沒烘**。
                                // ⇒ 而一個讀碼的結論值得一次獨立的檢驗：主貼圖裡有沒有高光像素，
                                //   在貼圖空間裡看一眼就知道，而那不需要對位、不需要 shader、
                                //   不需要畫面 —— 而那三樣今晚各坑過一次。
                                if let Ok(dir)=std::env::var("OK_IRISDUMP") {
                                    let _=std::fs::create_dir_all(&dir);
                                    for (name,bytes) in [("maintex",part.png.as_ref()),
                                                         ("overtex1",d.textures[0].as_ref()),
                                                         ("overtex2",d.textures[1].as_ref())] {
                                        if let Some(b)=bytes {
                                            let p=std::path::Path::new(&dir).join(format!("{key}.{name}.png"));
                                            match std::fs::write(&p,b) {
                                                Ok(())=>eprintln!("ok-extract: IRISDUMP wrote {} ({} bytes)",p.display(),b.len()),
                                                Err(e)=>eprintln!("ok-extract: IRISDUMP failed {}: {e}",p.display()),
                                            }
                                        } else {
                                            eprintln!("ok-extract: IRISDUMP {key}.{name} absent");
                                        }
                                    }
                                }
                                eprintln!("ok-extract: {line}");
                                crate::ffi::ffi_log(1,&line);
                            }
                            draw.apply(runtime.st(0.,0.),&runtime.raw_uvs,&mut part.uv2,&mut part.uv3);
                            // **折進 UV 之後的**有效縮放**，量在 UV 這一層**（2026-12-12）。
                            // 那個縮放在 `:3281` 被烘進 `sample_uvs`／`uv2`／`uv3`，所以讀卡器回讀的
                            // `_MainTex_ST` 縮放**恆為 1**（post-fold），不可與原作比；可比的是
                            // `runtime.st()`（pre-fold）。⇒ 而這一行走**第二條路**：直接量
                            // `sample_uvs` 的跨距除以原始 UV 的跨距 —— 那個比值**就是**有效縮放，
                            // 而它**不經過 ST** ⇒ 對第一條路的獨立確認。
                            // ⇒ 而它自帶陽性對照：**c08 的比值必須算出 1.0561 × 1.1361**（那一對
                            //   已經在 pre-fold 那一層逐位相符過）—— 若算不出來，是這個量法錯了。
                            if std::env::var("OK_IRISST_FLOATS").is_ok() {
                                let span=|uvs:&[[f32;2]]|->Option<[f32;2]>{
                                    if uvs.is_empty() {return None;}
                                    let mut lo=[f32::MAX;2];let mut hi=[f32::MIN;2];
                                    for uv in uvs {for c in 0..2 {lo[c]=lo[c].min(uv[c]);hi[c]=hi[c].max(uv[c]);}}
                                    Some([hi[0]-lo[0],hi[1]-lo[1]])};
                                // **第一版拿 `part.uvs` 當分母，而陽性對照當場不過**（c08 算出
                                // [1.0005, 1.0014] 而不是 [1.0561, 1.1361]）：`:3281` 傳給 `apply`
                                // 的 `main` 是 **`runtime.raw_uvs`**，不是 `part.uvs` ⇒ 兩個不同的
                                // 來源，那個比值沒有意義。⇒ 而那正是「一個量法要自帶一個已知答案」
                                // 的用處：那個對照把一個會被當成讀數的數字當場攔下來。
                                let raw=span(&runtime.raw_uvs);let folded=span(&draw.sample_uvs);
                                let ratio=match (raw,folded) {
                                    (Some(r),Some(f)) if r[0]>1e-6 && r[1]>1e-6 =>
                                        format!("[{:.7}, {:.7}]",f[0]/r[0],f[1]/r[1]),
                                    _=>"<不可算>".into()};
                                // **逐點倒出折好的取樣 UV**（2026-12-12，參考那一側要拿它去查
                                // 那張主貼圖的 alpha，把一個區間估計換成逐頂點的讀數）。
                                // **v 的約定**：這些是 Unity 的 UV（v 由下往上），而這一支 shader
                                // 在取樣時自己做 `lerp(v, 1-v, UVFlip)`（`ForgeEyeProgram.inl:36`）
                                // ⇒ 所以**由上往下數的貼圖列**是 `(1-v)*512` 或 `v*512`，取決於
                                // 那個 `UVFlip`，而**那個值我沒有讀到** ⇒ 兩種都附上，讓對面挑。
                                if let Ok(dir)=std::env::var("OK_IRISDUMP") {
                                    let _=std::fs::create_dir_all(&dir);
                                    let p=std::path::Path::new(&dir).join(format!("{key}.sample_uvs.tsv"));
                                    let mut out=String::from("index\tu\tv\trow_if_flip\trow_if_noflip\n");
                                    for (n,uv) in draw.sample_uvs.iter().enumerate() {
                                        out.push_str(&format!("{n}\t{:.7}\t{:.7}\t{:.3}\t{:.3}\n",
                                            uv[0],uv[1],(1.0-uv[1])*512.0,uv[1]*512.0));
                                    }
                                    match std::fs::write(&p,out.as_bytes()) {
                                        Ok(())=>eprintln!("ok-extract: IRISUV wrote {} ({} rows)",p.display(),draw.sample_uvs.len()),
                                        Err(e)=>eprintln!("ok-extract: IRISUV failed {}: {e}",p.display()),
                                    }
                                }
                                let line=format!("IRISUV part={key} raw_span={raw:?} folded_span={folded:?} \
                                    effective_scale={ratio} st_scale=[{:.7}, {:.7}] \
                                    raw_n={} folded_n={}",
                                    runtime.st(0.,0.)[0], runtime.st(0.,0.)[1],
                                    part.uvs.len(), draw.sample_uvs.len());
                                eprintln!("ok-extract: {line}");
                                crate::ffi::ffi_log(1,&line);
                            }
                            // EyeLookMaterialControll overrides MainTex ST each Update.
                            // Its transform is already on the dynamic UV stream.
                            part.main_tex_st=[1.,1.,0.,0.];
                        }
                    }
                    part.iris_runtime=Some(runtime);
                }
            }
            // The baseline is what apply_default_fbs baked into this mesh, with the inputs it had (an absent
            // controller as absent). A CPU head bakes the OBJ preview's pattern 0 at 80% open: assuming it closed
            // made every live mouth open twice, the tongue pushed out through the chin.
            fn none_if_empty(p:&[(i32,i32)])->Option<&[(i32,i32)]> {(!p.is_empty()).then_some(p)}
            let input=HeadFbsInput {mouth:none_if_empty(&part.mouth_patterns),
                eyes:none_if_empty(&part.eye_patterns),eyebrow:none_if_empty(&part.eyebrow_patterns)};
            let channels:Vec<&str>=part.blend_shapes.iter().map(|(name,_)|name.to_str().unwrap_or("")).collect();
            part.face_baseline_weights=default_fbs_weights(&part.name,&channels,Some(&input));
        }
    }
    // KK_InvisibleBody turns off every renderer under the body and head bones (body, face, eyes, hair) but not the
    // accessories at their attach points; the clothes hang under BodyTop and stay.
    if parsed_card.as_ref().is_some_and(|card| card.invisible_body) {
        for part in session_parts.iter_mut().filter(|p| !p.role.starts_with("clothes") && !p.role.starts_with("acc")) {
            part.render_visible = false;
            crate::oklib::note_hidden("invisible_body", &part.name);
        }
    }
    apply_copy_body_material(&mut session_parts, &copy_body_targets);
    apply_foreground_eyes(&mut session_parts, foreground_queues.as_deref(), parsed_card.as_ref());
    if let Some(card) = parsed_card.as_ref() {
        crate::material_editor::apply_character_renderer_modes(&mut session_parts, card, outfit);
    }
    assign_draw_layers(&mut session_parts);
    let session = crate::session::OkSession {
        pair_third:None,
        accessory_context,
        editor_pregnancy:Default::default(),
        pv_config,pv_mask:15,pv_fk:false,
        eye_look_config,
        eye_look_runtime:None,
            head_look:crate::head_look::HeadLook::default(),
            physx_secondary:false,
            external_animation:None,
            scene_gpu_parts:Vec::new(),
            physics:Default::default(),
            body_interaction:None,
        game_root: game_root.to_path_buf(),
        ramp_png,
        shadow_depth: configured_shadow_depth(game_root),
        line_width: configured_line_width(game_root),
        line_depth: configured_line_depth(game_root),
        kano_ver_shift: configured_kano_ver_shift(game_root),
        body_rest,
        body_dynamics,
        body_dynamic_runtime: None,
        yure_policy:None,dynamics_held:[false;4],
        body_colliders,
        clothes_dynamics,
        clothes_dynamic_runtime: None,
        bust_softness: parsed_card.as_ref().map_or(0.5, |c| c.bust_softness),
        bust_weight: parsed_card.as_ref().map_or(0.5, |c| c.bust_weight),
        collider_settings: { crate::ffi::ffi_log(0,&format!("ok-extract: KKS_Colliders {collider_settings:?}")); collider_settings },
        collider_overrides,
        head_rest,
        body_skel,
        head_skel,
        body_keys,
        head_keys,
        hand_shapes: crate::shape::hand::HandShapes::load(game_root),
        user_fk: Vec::new(),
        user_fk_ids: Default::default(),
        penis_size: Default::default(),
        skin_probe: Default::default(),
        user_bone_pos_scale: Vec::new(),
        user_bone_ps_ids: Default::default(),
        hand_shape_ids: Default::default(),
        studio_ik_solver: None,
        studio_ik: Vec::new(),
            studio_ik_rotations: Vec::new(),
            studio_ik_weights: Vec::new(),
            studio_ik_arm_pull_saved: None,
            expression_mask: None,
        correct,
        sex,
        type_bone,
        nip_stand_rate: nip,
        pushup,
        shape_body,
        shape_face,
        abm,
        style_card_abm: None,
        parts: session_parts,
        coordinate_count: parsed_card
            .as_ref()
            .map(|c| c.coordinate_count)
            .unwrap_or(0),
        skel_export: None,
        anim_time: f32::MAX,
        paired_ik_runtime: None,
        anim_clip: std::env::var("OK_POSE").unwrap_or_else(|_| "Stand_D_00".to_string()),
        anim_scene_mode: 0,
        limb_scene_mode: 0,
        mmdd_world_lock: false,
        mmdd_face_bone_dirty: false,
        active_shoe_meta,
        shoe_meta_known: true,
        live_face: None,
        copies_body: !copy_body_targets.is_empty(),
        body_cut: false,
        rig_of: None, layers: None,
        card_path: None,
        wardrobe_body_mask: None,
        wardrobe_quick_settle: false,
        hidden_parts: Vec::new(),
        cover_ready: None, live_body: None, live_hair: None,
        acc_cache: Default::default(),
        acc_parents: Vec::new(),
        face_runtime: Default::default(),
        anim_parameters: std::collections::HashMap::new(),
        anim_clock:Default::default(),anim_crossfade:None,anim_layer_crossfades:Default::default(),
        body_shaped: None,
        shape_reference_scratch: None,
        head_shaped: None,
        head_full_rest,
        head_full_posed: head_full_skel,
    };
    // Skin that comes out through her top is cut by her body's _AlphaMask (body_cover; 2026-12-22).
    let mut session = session;
    if !crate::looks::only() { crate::body_cover::apply(&mut session, manifest.clothes_states[0]); }
    if let Some(card) = parsed_card.as_ref() {
        crate::live_body::attach(&mut session, game_root, card, outfit, live_skin);
        crate::live_hair::attach(&mut session, card, outfit);
    }
    let session = session;
    // The premises of the Pregnancy+ filters, on every open: `moved=0` has many causes, a bone count
    // of 0 has one (crate::pregnancy::log_eligibility). The CLI never runs `pregnancy::apply`, so
    // without this line the only place to ask "can this garment inflate at all" was the reader.
    crate::pregnancy::log_eligibility(&session, parsed_card.as_ref()
        .map_or(0., |card| if card.pregnancy.enabled { card.pregnancy.get("inflationSize") } else { 0. }));
    // **`OK_PREG_APPLY=<inflationSize>` applies Pregnancy+ here, for diagnosis only.** The CLI never calls
    // `pregnancy::apply` (its call sites are the OK-card path and the editor), so from here there was no way
    // to see the clothes half of that plugin at all -- and the OBJ/manifest writers run after this, so the
    // same ruler can measure the geometry with and without it. The reader is unaffected: it pushes the
    // card's own settings through the editor path as before.
    if let Ok(request) = std::env::var("OK_PREG_APPLY") {
        let mut session = session;
        let mut settings = parsed_card.as_ref().map(|card| card.pregnancy.clone()).unwrap_or_default();
        settings.enabled = true;
        if let Ok(size) = request.trim().parse::<f32>() {
            settings.values.insert("inflationSize".to_string(), size);
        }
        // Every value the card carries, because `sculpt` takes its radius from `inflationMultiplier` and
        // uses `inflationSize` only as an on/off gate -- so what the card asks for and what we draw can
        // differ without any of these lines disagreeing.
        crate::ok_log!("ok-extract: preg-apply enabled={} values={:?}", settings.enabled, settings.values);
        let changed = crate::pregnancy::apply(&mut session, &settings);
        crate::ok_log!("ok-extract: preg-apply changed={changed}");
        return Ok(session);
    }
    Ok(session)
}

/// The body and head an open builds from the base bundles (ChaControl.Load, LoadCharaFbxData, the head armature and
/// face controllers): they depend on the card's sex, head and resolves only, not on the outfit or garment states.
#[derive(Clone)]
struct BaseStage {
    /// Whether the head the card names was actually adopted (its prefab was found in its own bundle).
    head_from_list_adopted: bool,
    body_bundle: PathBuf,
    skin_material_bundle: Option<std::sync::Arc<crate::unity::ParsedBundle>>,
    vanilla_head_bundle: PathBuf,
    body_meshes: Vec<ExtractedMesh>,
    body_skel: Option<crate::pose::Skeleton>,
    body_texs: Vec<(String, Vec<u8>)>,
    pv_config: Option<crate::pv::Config>,
    eye_look_config: Option<crate::eye_look::Config>,
    parsed_head: std::sync::Arc<crate::unity::ParsedBundle>,
    head_texs: Vec<(String, Vec<u8>)>,
    head_main: String,
    head_shape_keys: std::collections::HashMap<String, Vec<crate::shape::Keyframe>>,
    head_skel: Option<crate::pose::Skeleton>,
    head_meshes: Vec<ExtractedMesh>,
    head_mouth_patterns: std::collections::HashMap<String, (usize, Vec<(i32, i32)>)>,
    head_eye_patterns: std::collections::HashMap<String, (usize, Vec<(i32, i32)>)>,
    head_eyebrow_patterns: std::collections::HashMap<String, (usize, Vec<(i32, i32)>)>,
    head_face_settings: [f32; 12],
    /// `SetRenderQueue_Custom.m_queueDatas` of the head prefab, by GameObject name
    /// (`foreground_queues_of_head`): what `foregroundEyes`/`foregroundEyebrow` switch between. `None`: the answer
    /// is not known here (an unrecorded library model and no installation to read the bundle from).
    foreground_queues: Option<Vec<(String, Vec<(i32, i32, i32)>)>>,
    head_eye_materials: std::collections::HashMap<String, [f32; 14]>,
    head_fbs_sources: std::collections::HashMap<String, String>,
    body_rest: Option<crate::pose::Skeleton>,
    body_dynamics: crate::dbone::ver02::BodyDynamicSet,
    body_colliders: crate::dbone::BodyColliderSet,
    clothes_dynamics: crate::dbone::DBoneSet,
    head_rest: Option<crate::pose::Skeleton>,
}

/// `bake_clothes_create_textures` once per view, card, outfit and garment (`part`: main kind or sub kind with its
/// colour channel): its colours and patterns follow from those, and the garment states, which a conversion opens each
/// outfit in six of, do not enter. The first open's bake read what it reads.
#[allow(clippy::too_many_arguments)]
fn bake_clothes_create_memo(game_root: &Path, card: &CardInfo, outfit: i32, part: &str, zip: Option<&Path>, entry: &ListEntry,
    cols: [[f32; 4]; 4], pats: &[crate::clothes_texture::ClothesPatternSrc], head_texs: &[(String, Vec<u8>)], body_texs: &[(String, Vec<u8>)])
    -> ([Option<Vec<u8>>; 3], bool) {
    crate::view_memo(format!("bake_clothes_create|{:016x}|{outfit}|{part}|{}|{}|{}|{}|{zip:?}|{cols:?}", card.source_digest,
        entry.category_no, entry.id, entry.main_ab, entry.main_data),
        || bake_clothes_create_textures(game_root, entry, cols, pats, head_texs, body_texs))
}

/// The liquid textures (`_liquidmask` region mask, `_Texture2` pattern, `_Texture3` normal) of a character's draw material,
/// oriented like the other raw masks the skin samples on UV0 (`orient`; the head's extras are flipped later with the rest).
pub(crate) fn add_draw_liquid_textures(bundle: &crate::unity::ParsedBundle, mat: &crate::unity::MeshMaterial, mesh: &mut ExtractedMesh, orient: bool) {
    for property in ["_liquidmask", "_Texture2", "_Texture3"] {
        let Some(name) = mat.slot(property) else { continue };
        let Some(png) = bundle.texture_png_named(name) else {
            // **`_Texture2` unbound means the garment disappears, and this was the silent path to it.**
            // `ForgeAlphaProgram.inl:24-31` samples Texture4 -- `_Texture2` by the forward table
            // (`ForgeAlphaBindings.inl:40`) -- takes its `.w` as the opacity (`o0.w=r0.y`), and clips the texel
            // when `min(r0.x, 10*alpha) < 0.5`. `_Texture2`'s declared default is **black**
            // (`ForgeAlphaBindings.inl:112`), so a slot we failed to fill leaves alpha 0 and every texel of
            // that material is clipped: cloth gone, skin behind it visible. The clip never reads `_AlphaMask`,
            // which is why a garment with no `_AlphaMask` slot can still vanish.
            // The old code skipped here without a word, and the only trace was an `OK_DIAG` `eprintln!` that
            // UE cannot hear either. A named slot we could not decode is a defect, so it says so always.
            crate::ok_log!("ok-extract: ERROR clothes texture slot {property}={name:?} on {} (material {}) \
                could not be decoded from its bundle; the shader's declared default applies, and for \
                _Texture2 that default is black alpha, which clips the whole material",
                mesh.name, mat.name);
            continue;
        };
        mesh.shader_extra_textures.insert(property.into(), if orient { orient_raw_mask(png) } else { png });
        if let Some(s) = bundle.texture_sampling_named(name) {
            mesh.runtime_textures.insert(property.into(), [s.filter, s.wrap_u, s.wrap_v, i32::from(s.srgb), s.mip_count]);
        }
    }
    // Always, not behind `OK_DIAG`: `_Texture2` carries the opacity this family is clipped on, so "which of
    // these three ended up bound" is the first thing anyone asks when a garment is missing. `bound=0` for
    // `_Texture2` on a part that should be visible is the whole answer, and it used to take a rebuild with an
    // env var to see it. Sizes come from the PNG's own IHDR so a 0-byte and a real image cannot be confused.
    let dims = |p: &str| -> String {
        match mesh.shader_extra_textures.get(p) {
            None => "absent".to_owned(),
            Some(b) if b.len() >= 24 && &b[1..4] == b"PNG" => {
                let n = |o: usize| u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
                format!("{}x{}", n(16), n(20))
            }
            Some(b) => format!("{}B not-a-png", b.len()),
        }
    };
    crate::ok_log!("ok-extract: CLOTHESCLIP {} mat={} slots={:?} bound=[_liquidmask {} _Texture2 {} _Texture3 {}] \
        (the clip reads _Texture2.a; its declared default is black)",
        mesh.name, mat.name,
        ["_liquidmask", "_Texture2", "_Texture3"].map(|p| mat.slot(p).map(str::to_string)),
        dims("_liquidmask"), dims("_Texture2"), dims("_Texture3"));
}

fn stock_body_from_base_bundle(
    bundle: &crate::unity::ParsedBundle,
    meshes: &[ExtractedMesh],
    base_skeleton: Option<crate::pose::Skeleton>,
    body_sex: i32,
) -> Option<crate::pose::Skeleton> {
    // Both stock oo_base bundles use these mesh IDs for the full-resolution bodies.
    const FEMALE_MESH: i64 = -3792098243900159189;
    const MALE_MESH: i64 = -3862836432449208001;
    const FEMALE_BONES: usize = 100;
    let mesh_id = if body_sex == 0 { MALE_MESH } else { FEMALE_MESH };
    let mesh = meshes.iter().find(|mesh| mesh.path_id == mesh_id && mesh.name == "o_body_a")?;
    if let Some(skeleton) = mesh.smr_skel.clone().or_else(|| bundle.available_skeleton(mesh_id)) {
        return Some(skeleton);
    }
    let mut skeleton = base_skeleton?;
    if skeleton.source_mesh == mesh_id {
        return Some(skeleton);
    }
    // Older library bundles captured one skeleton with the raw meshes. In both games the
    // female renderer uses the male renderer's first 100 bone slots in the same order.
    // Keep the transform tree, and let the selected mesh supply its own bind matrices.
    if mesh_id == FEMALE_MESH && skeleton.source_mesh == MALE_MESH
        && skeleton.smr_count == FEMALE_BONES + 1 && mesh.bind_poses.len() == FEMALE_BONES
        && skeleton.names.get(FEMALE_BONES).is_some_and(|name| name == "cf_d_bust00")
    {
        skeleton.smr_count = FEMALE_BONES;
        skeleton.source_mesh = mesh_id;
        return Some(skeleton);
    }
    None
}

fn base_bundles_stage(game_root: &Path, parsed_card: &Option<CardInfo>, vanilla: &ChaListCatalog,
    guid_index: &std::collections::HashMap<String, PathBuf>, mods_dir: &Path) -> Result<BaseStage, String> {
    let body_bundle = game_root.join("abdata/chara/oo_base.unity3d");
    // ChaControl.InitBaseCustomTextureBody loads the draw material from
    // mm_base, independently of the body mesh bundle (ChaControl.cs:10709).
    let skin_material_bundle = crate::gamefs::read_source(game_root.join("abdata/chara/mm_base.unity3d"))
        .ok().map(crate::unity::parse_bundle_cached);
    let head_bundle = game_root.join("abdata/chara/bo_head_00.unity3d");
    // Sideloader lets a mod replace a vanilla assetbundle, and the reference KK installation has one for
    // `bo_head_00` (`[stinger722][KK]Face Fixes v2.0`, the only archive here holding that path): the game draws
    // the mod's head. The bytes are adopted below, next to the list head's, from memory -- writing them to one
    // fixed temp file name (`%TEMP%/ok_bo_head_00.unity3d`) was the defect the list-head path already fixed for
    // itself (`accessory_bundle_bytes` below): cards opening at once overwrote it for each other, and
    // `sqlcache::file_key` then stamped that shared path.
    let head_override = crate::mods::override_bundle_with_source_optional(mods_dir, "chara/bo_head_00.unity3d");
    let t_body = Instant::now();
    let (mut body_meshes, mut body_skel, body_texs) = load_base_bundle(&body_bundle);
    profile_tick("load_base_bundle body", t_body);
    check_preempted()?; // a background warm gives way to the card the user opens
    // StudioEditor builds the head from the armature prefab `p_cf_head_bone`
    // (in the base bundle) parented under `cf_s_head`, not from the head mesh's
    // own SMR skeleton (KoikatsuCharacterAssembler.cs:237-274). That armature
    // has the full head bone tree (97 bones, scale 1) so the head/hair scale is
    // inherited from `cf_s_head` alone.
    let body_bundle_bytes = crate::gamefs::read_source(&body_bundle).unwrap_or_default();
    let parsed_body = crate::unity::parse_bundle_cached(body_bundle_bytes.clone());
    parsed_body.configure_game_references(game_root);
    // ChaControl.Load: sexFemale selects p_cf_body_00 or p_cm_body_00.
    // Filtering the requested prefab prevents a largest-mesh female fallback.
    // **Which sex is the resolved body's, not the card's** (crate::mods::body_sex_for_card):
    // UncensorSelector.cs:1209/1211 registers the asset per registered body, so a male card naming
    // Default.Body.Female gets p_cf_body_00 -- and taking it from the card is what put c12's male belly
    // through its female jacket (§AR122).
    let body_sex = parsed_card.as_ref().map_or(1, |card|
        crate::mods::body_sex_for_card(game_root, card.body_guid.as_deref(), card.sex));
    let body_prefab = if body_sex == 0 { "p_cm_body_00" } else { "p_cf_body_00" };
    let recorded = parsed_body.has_prefab_mesh_source(body_prefab);
    // The generic bundle scan picks one skeleton by bone count. In KK the male
    // body has one more bone, even when the card asks for the female prefab.
    let exact = if recorded {
        Some(parsed_body.clone())
    } else {
        crate::gamefs::installation_source(&body_bundle).map(|source| {
            let native = crate::unity::parse_bundle_cached(source);
            native.configure_game_references(game_root);
            native
        })
    };
    let mut body_mesh_source = "prefab";
    let mut selected_body = None;
    if let Some(exact) = exact {
        let (meshes, _) = exact.meshes_for_maindata(body_prefab);
        let mesh = meshes.iter().find(|mesh| mesh.name.eq_ignore_ascii_case("o_body_a"));
        if let Some(skeleton) = mesh.and_then(|mesh| mesh.smr_skel.clone().or_else(|| exact.available_skeleton(mesh.path_id))) {
            selected_body = Some(skeleton);
            body_meshes = meshes;
        }
    }
    if selected_body.is_none() {
        body_mesh_source = "stock-mesh";
        selected_body = stock_body_from_base_bundle(&parsed_body, &body_meshes, body_skel.take(), body_sex);
    }
    body_skel = Some(selected_body.ok_or_else(|| format!("body prefab {body_prefab} has no available skinned o_body_a"))?);
    // Which body asset this open actually used, **on both arms and in the game's log too**. B line asked
    // for it by name: its acceptance shot could see that c12's belly still pokes through the jacket but
    // not which body was picked, so it had to guess (and guessed the mesh, while the uncensor step had
    // already replaced that). Two faces of "nothing was said" met here: the line above is `eprintln!`, so
    // the reader never shows it, and it only printed on the male arm, so picking the female body said
    // nothing at all. The vertex count is here because the next question is always *which* mesh: the
    // stock male `o_body_a` is 6823 and `p_cf_body_00` is 8302 (`mods.rs`), so one line settles it.
    crate::ok_log!("ok-extract: body prefab target {body_prefab} source={body_mesh_source} (body sex {body_sex}, card sex {}), o_body_a {} verts",
        parsed_card.as_ref().map_or(-1, |card| card.sex),
        body_skel.as_ref().and_then(|s| pick_path(&body_meshes, "o_body_a", s.source_mesh))
            .or_else(|| pick_named(&body_meshes, "o_body_a")).map_or(0, |m| m.positions.len()));
    if let (Some(body), Some(bone_prefab)) = (
        body_skel.as_mut(), parsed_body.skeleton_for_prefab_name("p_cf_body_bone"),
    ) {
        // The female body's renderer is bound to p_cf_body_bone (Skeleton::overwrite_shared_locals); OK_BODY_BONE_LOCALS=0
        // keeps the body prefab's own copy, for before/after comparisons.
        if body_sex != 0 && std::env::var("OK_BODY_BONE_LOCALS").ok().as_deref() != Some("0") {
            body.overwrite_shared_locals(&bone_prefab);
        }
        let added = body.merge_missing_tree_transforms(&bone_prefab);
        if added > 0 {
            eprintln!("ok-extract: body collider tree merged {added} transforms");
        }
    }
    // ChaControl.cs:8085-8104: objHeadBone = `p_cf_head_bone` loaded from
    // `studio/base/00.unity3d` (not oo_base), parented under cf_s_head.
    let head_bone_bundle = game_root.join("abdata/studio/base/00.unity3d");
    let parsed_head_rig=crate::mods::override_bundle(&game_root.join("mods"),"studio/base/00.unity3d").map(crate::unity::SourceBytes::from)
        .or_else(||crate::gamefs::read_source(&head_bone_bundle).ok()).map(crate::unity::parse_bundle_cached);
    let prefab_head_skel = parsed_head_rig.as_ref()
        .and_then(|rig|rig.skeleton_for_prefab_name("p_cf_head_bone"))
        .or_else(|| parsed_body.skeleton_for_prefab_name("p_cf_head_bone"));
    let pv_config=parsed_head_rig.as_ref().and_then(|rig|rig.studio_pv_config("p_cf_body_bone"));
    if let (Some(body),Some(rig))=(&mut body_skel,&parsed_head_rig) {
        if let Some(source)=rig.skeleton_for_prefab_name("p_cf_body_bone") {body.merge_missing_tree_transforms(&source);}
    }
    let head_has_eye_controller=parsed_head_rig.as_ref().map_or_else(
        ||parsed_body.prefab_has_component_field("p_cf_head_bone","eyeLookScript"),
        |rig|rig.prefab_has_component_field("p_cf_head_bone","eyeLookScript"));
    let mut eye_look_config=parsed_head_rig.as_ref().and_then(|rig|rig.eye_look_config("p_cf_head_bone"))
        .or_else(||parsed_body.eye_look_config("p_cf_head_bone"));
    // EyeLookCalc.Awake runs on the newly instantiated rig BEFORE copying the
    // selected head prefab or applying sliders/ABMX. Preserve that Init basis.
    if let (Some(c),Some(rig))=(&mut eye_look_config,&prefab_head_skel) {
        c.init=crate::eye_look::Runtime::init_from_skeleton(rig,c);
    }
    let t_head = Instant::now();
    let head_bundle_bytes = crate::gamefs::read_source(&head_bundle).unwrap_or_default();
    // The bytes the head prefab is read from: the list head's own bundle once one is adopted below, else these.
    // `foreground_queues_of_head` asks those bytes, not the vanilla bundle's: a mod head's renderers are in the
    // mod's bundle, and asking the vanilla one answered nothing at all for every card with a head mod (2026-11-25).
    let mut head_prefab_src = head_bundle_bytes.clone();
    let mut parsed_head = crate::unity::parse_bundle_cached(head_bundle_bytes);
    profile_tick("load_base_bundle head", t_head);
    let t_base_seg = Instant::now();
    let mut head_texs = parsed_head.textures_keep_base();
    // The game instantiates the list entry's `MainData` prefab; the bundle holds
    // several prefabs that reuse mesh names with different SMR bone lists. Only
    // the active prefab's meshes have the SMR the live game uses (e.g. the iris
    // is 1 bone, the sclera 54), so filter to it instead of name-matching.
    // `mod_catalog.get(100, headId)` is ambiguous: every sideloader head reuses
    // a small local id (usually 1). Resolve the card's own KKEx row, same as
    // the face texture.
    let mut face_zip_lists = std::collections::HashMap::new();
    let face_entry = parsed_card.as_ref().and_then(|card| {
        resolve_face_entry(&vanilla, card, &guid_index, &mut face_zip_lists)
    });
    if let Some(card) = parsed_card.as_ref() {
        if face_entry.is_none() && card.resolves.iter().any(|r| {
            r.category_no == 100 && r.property.to_ascii_lowercase().contains("headid")
        }) {
            // The mod is not installed: the game keeps its default head.
            eprintln!("ok-extract: head KKEx resolve has no list entry for headId={}; default head", card.head_id);
        }
    }
    let mut head_main = face_entry
        .as_ref()
        .map(|e| e.info("MainData"))
        .filter(|s| !s.is_empty() && s != "0")
        .unwrap_or_else(|| "p_cf_head_00".to_string());
    let head_shape_asset = face_entry
        .as_ref()
        .map(|e| e.info("ShapeAnime"))
        .filter(|s| !s.is_empty() && s != "0")
        .unwrap_or_else(|| "cf_anmShapeHead_00".to_string());
    eprintln!(
        "ok-extract: head entry={} main={} ab={}",
        face_entry.as_ref().map(|e| e.name.as_str()).unwrap_or("none"),
        head_main,
        face_entry.as_ref().map(|e| e.main_ab.as_str()).unwrap_or("")
    );
    // The `bo_head_00` override, adopted here so the list head below still wins over it (the game instantiates the
    // list entry's own `MainAB`; a replaced vanilla file is only what a miss falls back to).
    //
    // It is adopted only when it ships the face's own two textures. The objection this code carried until
    // 2026-12-09 -- "its bundle omits cf_face_00_t/_mc, so the custom face texture keeps using the vanilla
    // bundle's textures", and "its detail maps are not provided, so rendering the override against the vanilla
    // textures is worse than the vanilla meshes" -- is a statement about mixing the override's meshes with
    // vanilla textures, and whether it holds is per archive, not per generation: `[stinger722][KK]Face Fixes
    // v2.0` ships 18 textures including `cf_face_00_t`, `cf_face_00_t_low`, `cf_face_00_mc` and
    // `cf_face_00_mc_low` (so there is no mixing), while `[DeathWeasel][KKS] Face Fixes v2.0` ships 14 and
    // neither name (so there is, and vanilla stays). Measured 2026-12-09 on both archives' own bundles.
    // `OK_FACE_FIXES=1` adopts whatever the installation holds, `=0` keeps vanilla.
    //
    // What adopting changes, measured on the two assets by the B line (2026-12-08, `0373b9ebf`): the face's
    // tangents, 124 of them. Nothing else -- the two assets' normals agree to 1.5e-7 and their positions to
    // 7.5e-8. The 8.2 mm over 1112 vertices that the original's face differs from *both* assets by has another
    // rewriter, which is not this: that difference is still there after this change, and that is not this change
    // failing to take.
    let mut override_shape_keys = None;
    let mut override_head_key = None;
    let forced = std::env::var("OK_FACE_FIXES").ok();
    if let Some((archive, bytes)) = head_override.filter(|_| forced.as_deref() != Some("0")) {
        let src = crate::unity::SourceBytes::from(bytes.clone());
        let parsed = crate::unity::parse_bundle_cached(src.clone());
        let dir = parsed.texture_directory();
        let face_texs = ["cf_face_00_t", "cf_face_00_mc"];
        let ships = face_texs.iter().filter(|n| dir.names.contains_key(**n)).count();
        if forced.is_some() || (ships == face_texs.len() && dir.complete) {
            let (ms, _) = parsed.meshes_for_maindata(&head_main);
            if crate::unity::has_renderer_named(&ms, "cf_O_face") {
                let mut texs = parsed.textures_keep_base();
                let have: std::collections::HashSet<String> =
                    texs.iter().map(|(n, _)| n.to_ascii_lowercase()).collect();
                let own = texs.len();
                for (n, b) in std::mem::take(&mut head_texs) {
                    if !have.contains(&n.to_ascii_lowercase()) { texs.push((n, b)); }
                }
                eprintln!("ok-extract: bo_head_00 override adopted from {} meshes={} textures={} \
                    (+{} kept from vanilla)", archive.display(), ms.len(), own, texs.len() - own);
                head_texs = texs;
                let trial = crate::shape::load_head_keys_named_bytes(&bytes, &head_shape_asset);
                if trial.is_empty() {
                    eprintln!("ok-extract: bo_head_00 override has no {head_shape_asset}; vanilla shape keys");
                } else {
                    override_shape_keys = Some(trial);
                }
                override_head_key = Some(crate::sqlcache::zip_key(&archive, "chara/bo_head_00.unity3d"));
                parsed_head = parsed;
                head_prefab_src = src;
            } else {
                eprintln!("ok-extract: bo_head_00 override has no cf_O_face for main={head_main}, keeping vanilla");
            }
        } else {
            eprintln!("ok-extract: bo_head_00 override from {} not adopted: it ships {ships} of \
                cf_face_00_t/cf_face_00_mc (directory complete={}), so its meshes would draw against vanilla \
                face textures. OK_FACE_FIXES=1 adopts it anyway", archive.display(), dir.complete);
        }
    }
    // ChaControl.LoadCharaFbxData (ChaControl.cs:10596-10607) instantiates
    // `GetInfo(MainAB)` / `GetInfo(MainData)`, not always vanilla bo_head_00.
    // A sideloader head (KK_384283 Head Mod) ships its own mesh and eye textures.
    // Shape curves live in the same bundle as the head prefab (`ShapeAnime` =
    // `cf_anmShapeHead_00`). A sideloader head's curves are the mod's face
    // algorithm; vanilla keys are only the fallback when that asset is absent.
    let mut head_from_list_adopted = false;
    let mut mod_shape_keys = None;
    // `head_bundle` is the installation's own file, so `file_key` stamps it; the override's bytes are keyed by the
    // archive that holds them, the same way the list head below keys a zipmod's.
    let mut head_key = override_head_key.unwrap_or_else(|| crate::sqlcache::file_key(&head_bundle));
    if let Some(entry) = face_entry.as_ref() {
        let ab = entry.main_ab.as_str();
        if !ab.is_empty()
            && ab != "0"
            && !ab.eq_ignore_ascii_case("chara/bo_head_00.unity3d")
        {
            let zip = entry.extra.get("__zip").map(std::path::Path::new);
            if let Some(bytes) = accessory_bundle_bytes(game_root, zip, entry) {
                // Read from the bundle in memory (it was written to one temporary file name that cards opening at once
                // overwrote for each other).
                let trial = crate::shape::load_head_keys_named_bytes(&bytes, &head_shape_asset);
                if !trial.is_empty() {
                    eprintln!(
                        "ok-extract: head shape keys from mod bundle n={}",
                        trial.len()
                    );
                    mod_shape_keys = Some(trial);
                }
                let parsed = crate::unity::parse_bundle_cached(bytes.clone());
                let (ms, _) = parsed.meshes_for_maindata(&head_main);
                // **The prefab being there is the whole test.** `ChaControl.cs:5693` instantiates the head the
                // list row names and looks inside it for nothing; `ChaReference.cs:231-241` then finds the face,
                // the brows and the eyes by GameObject name and `.SafeProc`s past whatever is missing, so a head
                // that has no `cf_O_face` at all is still worn -- it just gets none of the card's face textures.
                // Requiring a face here left such a head unadopted while the resolve loop pushed its prefab
                // anyway: the card wore two heads at once (2026-12-17).
                if !ms.is_empty() {
                    eprintln!(
                        "ok-extract: head from list ab={ab} main={head_main} meshes={}{}",
                        ms.len(),
                        if crate::unity::has_renderer_named(&ms, "cf_O_face") { "" }
                        else { " (no cf_O_face: the card's face textures are not applied to it)" }
                    );
                    head_from_list_adopted = true;
                    let mut texs = parsed.textures_keep_base();
                    let have: std::collections::HashSet<String> =
                        texs.iter().map(|(n, _)| n.to_ascii_lowercase()).collect();
                    for (n, b) in std::mem::take(&mut head_texs) {
                        if !have.contains(&n.to_ascii_lowercase()) {
                            texs.push((n, b));
                        }
                    }
                    head_texs = texs;
                    parsed_head = parsed;
                    head_prefab_src = bytes;
                    head_key = match zip {
                        Some(z) => crate::sqlcache::zip_key(z, ab),
                        None => format!("ab:{ab}|v{}", crate::sqlcache::CACHE_VER),
                    };
                } else {
                    eprintln!("ok-extract: list head ab={ab} main={head_main} has no renderers at all, keeping vanilla");
                }
            }
        }
    }
    // **A prefab name belongs to the bundle it was read from.** When the list head's own bundle is not adopted (its
    // meshes are unreadable here, or it ships no `cf_O_face`), the vanilla head bundle stays -- but `head_main` was
    // still the mod's prefab name, and asking the vanilla bundle for a prefab it does not have falls through to the
    // fuzzy mesh-name search, which matches meshes by name and so returns them **with no renderer and therefore no
    // material at all**. Those parts reach UE as `"material": null`: no shader name, no shared family, and a cooked
    // build drew nothing -- twelve head parts of `Koikatu_F_20230402223052486_Haruno Chika.png` (`Asagi_Igawa_Head`,
    // whose meshes live in dependency CABs this installation does not have) and a black face, 2026-12-17.
    // Falling back to the vanilla prefab name is what the game does when a head mod is absent.
    if !crate::unity::parse_bundle_ref(&head_prefab_src).contains_prefab(&head_main) && head_main != "p_cf_head_00" {
        eprintln!("ok-extract: head prefab {head_main} is not in the bundle being used; \
            the vanilla p_cf_head_00 is drawn instead");
        head_main = "p_cf_head_00".to_string();
    }
    // `ChaForegroundComponent` flips these on the head prefab's eye/eyebrow renderers; the queue numbers are
    // serialized in the prefab, so they are read here once per head rather than guessed.
    let foreground_queues = foreground_queues_of_head(&head_prefab_src, &head_main, &head_bundle, parsed_card.as_ref());
    profile_tick("base: head textures", t_base_seg);
    let t_base_seg = Instant::now();
    // The list head's own curves, else the adopted override's, else the installation's file. (Until 2026-12-09 the
    // override's came from a temp copy, so this had a second branch reading the vanilla bundle when the override
    // had no such asset; `override_shape_keys` stays None in that case, so the `unwrap_or_else` is that branch.)
    let head_shape_keys = mod_shape_keys.or(override_shape_keys)
        .unwrap_or_else(|| crate::shape::load_head_keys_named(&head_bundle, &head_shape_asset));
    if head_shape_keys.is_empty() {
        eprintln!("ok-extract: head ShapeAnime asset missing: {head_shape_asset}");
    }
    let t_head_md = Instant::now();
    let (head_filtered, mut head_skel) =
        if crate::material_editor::maker_renderer_defaults_requested() {
            parsed_head.meshes_for_maindata(&head_main)
        } else if let Some(hit) = crate::sqlcache::load_prefab(game_root, &head_key, &head_main) {
            eprintln!("ok-extract: sql head prefab hit {head_main}");
            hit
        } else {
            let got = parsed_head.meshes_for_maindata(&head_main);
            crate::sqlcache::store_prefab(
                game_root,
                &head_key,
                &head_main,
                &got.0,
                got.1.as_ref(),
            );
            got
        };
    profile_tick("meshes_skel_for_maindata head", t_head_md);
    profile_tick("base: head shape keys+md", t_base_seg);
    let t_base_seg = Instant::now();
    let head_meshes = if head_filtered.is_empty() {
        parsed_head.decode_all().0
    } else {
        head_filtered
    };
    let head_mouth_patterns = parsed_head.face_mouth_patterns(&head_main);
    let head_eye_patterns = parsed_head.face_control_patterns(&head_main,"EyesCtrl");
    let head_eyebrow_patterns = parsed_head.face_control_patterns(&head_main,"EyebrowCtrl");
    let mut head_face_settings=parsed_head.face_runtime_settings(&head_main);
    head_face_settings[3]=if parsed_card.as_ref().map_or(true,|card|card.eyes_blink) {1.}else{0.};
    head_face_settings[11]=if head_has_eye_controller {1.}else{0.};
    // **那三個 `EyeLook*Correct` 我們實際解析到多少**（2026-12-12）。它們是 UE 側
    // `KKPreviewActor.cpp:10585` 的 `OKEyeCorrectOpenMax` 的三個輸入（slot 8／9／10），
    // 而那條鏈是產品每幀跑的那一條 —— 所以這三個數不是診斷用的好奇，它們直接進畫面。
    // 參考那一側量到的是 **Up 0 ／ Down 0.33 ／ Side 0.17**（十二張卡相同），
    // 而 `unity.rs:3406` 的回退預設是 **0.1／0.3／0.1** ⇒ 三個都不一樣
    // ⇒ **所以「我們讀到的是資產的值，還是回退到了那個錯預設」決定那條鏈對不對**，
    // 而在這之前沒有人印過它。`unity.rs:3433` 的註解記著一次實機讀到 `up8 = 0`
    // —— 而 0 正好**就是**參考那一側的 Up ⇒ 那一筆可能一直是對的而被當成了可疑。
    // 兩邊都要看得到 ⇒ `eprintln!`（CLI）＋ `ffi_log`（讀卡器／遊戲）各一份。
    if std::env::var("OK_EYECORRECT").is_ok() {
        let line=format!("EYECORRECT head={head_main} up8={} down9={} side10={} \
            open_min4={} fixed6={} gaze_gate11={} (fallbacks would be 0.1/0.3/0.1)",
            head_face_settings[8],head_face_settings[9],head_face_settings[10],
            head_face_settings[4],head_face_settings[6],head_face_settings[11]);
        eprintln!("ok-extract: {line}");
        crate::ffi::ffi_log(1,&line);
    }
    let head_eye_materials=parsed_head.eye_material_settings(&head_main);
    eprintln!("ok-extract: head eye look materials {:?}",head_eye_materials.iter().map(|(k,v)|(k.as_str(),v[0],v[9])).collect::<Vec<_>>());
    // Emitted material passes may have a different display name but retain
    // the source renderer's entire FBS controller identity.
    let head_fbs_sources = std::collections::HashMap::<String, String>::new();
    eprintln!("ok-extract: head FaceBlendShape mouth targets={} eyes={} eyebrow={}",
        head_mouth_patterns.len(),head_eye_patterns.len(),head_eyebrow_patterns.len());
    // ChaControl.cs:8115 + 8497: aaWeightsHead.CreateBoneList(objHeadBone =
    // "p_cf_head_bone") then AssignedWeightsAndSetBounds remaps every head SMR's
    // own bone list (component.bones[i].name) onto that armature. Set
    // `OK_OLDPHEAD` to keep the head mesh prefab's own SMR skeleton instead.
    if std::env::var("OK_OLDPHEAD").is_ok() {
        if let Some(face) = head_meshes
            .iter()
            .find(|m| m.name.eq_ignore_ascii_case("cf_O_face"))
        {
            if let Some(s) = parsed_head.skeleton(face.path_id) {
                head_skel = Some(s);
            }
        }
    } else if let Some(s) = prefab_head_skel.clone() {
        eprintln!(
            "ok-extract: head_skel = p_cf_head_bone ({} bones)",
            s.names.len()
        );
        head_skel = Some(s);
    }
    // StudioEditor instantiates p_cf_head_bone then RebindSkinning every head
    // SMR onto that full name map. The face SMR is only 45 bones; iris/sclera
    // extras (cf_J_hitomi_tx_*) live in tfs but not in names until we append.
    if let Some(sk) = head_skel.as_mut() {
        let before = sk.names.len();
        sk.include_tree_bones();
        if sk.names.len() != before {
            eprintln!(
                "ok-extract: head_skel include_tree_bones smr={} names={} tfs={} hitomi={}",
                sk.smr_count,
                sk.names.len(),
                sk.tfs.len(),
                sk.index_of("cf_J_hitomi_tx_L").is_some()
            );
        }
    }
    // ChaControl.cs:8630 `CommonLib.CopySameNameTransform(objHeadBone, objHead)`:
    // the head mesh prefab's LOCAL transforms overwrite every same-named node of
    // `p_cf_head_bone` before the face shape is applied (ChaControl.cs:8726
    // InitShapeFace targets objHeadBone). The armature authors the head attach
    // nodes at different positions than the mesh, so without this the hair
    // accessories hang ~0.03 high / ~0.016 forward (see pose.rs).
    if std::env::var("OK_NOCOPYTRF").is_err() {
        if let Some(mesh_skel) = parsed_head.skeleton_for_prefab_name(&head_main) {
            if let Some(sk) = head_skel.as_mut() {
                let changed = crate::pose::copy_same_name_transform(sk, &mesh_skel);
                if changed > 0 {
                    eprintln!(
                        "ok-extract: CopySameNameTransform head mesh '{}' onto p_cf_head_bone changed={changed}",
                        head_main
                    );
                }
            }
        }
    }
    // The supplied Studio T-pose captures use ChaControl's !hiPoly body-bone
    // reference layout even though their generated texture RTs use the 1024px
    // path. Keep texture resolution selection separate from attach nodes.
    // OK_BONE_HIPOLY=1 opts into the unmodified prefab references.
    if std::env::var("OK_BONE_HIPOLY").ok().as_deref() != Some("1") {
        if let Some(sk) = body_skel.as_mut() {
            crate::pose::apply_low_poly_body_references(sk);
        }
    }
    let body_rest = body_skel.clone();
    // Parse local PPtrs against the original prefab IDs. Merging the tree
    // into the SMR rig assigns synthetic IDs; runtime rebinds by these names.
    let body_dynamics = parsed_body.skeleton_for_prefab_name("p_cf_body_bone")
        .map(|s| parsed_body.body_dynamics_for_skeleton(&s)).unwrap_or_default();
    let body_colliders = parsed_body.skeleton_for_prefab_name("p_cf_body_bone")
        .map(|s| parsed_body.body_colliders_for_skeleton(&s)).unwrap_or_default();
    profile_tick("base: body dynamics+colliders", t_base_seg);
    let clothes_dynamics = crate::dbone::DBoneSet::default();
    eprintln!("ok-extract: body Ver02 components={}", body_dynamics.len());
    let head_rest = head_skel.clone();
    Ok(BaseStage { head_from_list_adopted, body_bundle, skin_material_bundle, vanilla_head_bundle: head_bundle, body_meshes, body_skel, body_texs,
        pv_config, eye_look_config, parsed_head, head_texs, head_main, head_shape_keys, head_skel,
        head_meshes, head_mouth_patterns, head_eye_patterns, head_eyebrow_patterns, head_face_settings,
        foreground_queues, head_eye_materials, head_fbs_sources, body_rest, body_dynamics, body_colliders, clothes_dynamics, head_rest, })
}

/// What the lists stage (OK_PROFILE "lists+mods+guids") hands the rest of the open. The two scopes hold the
/// session's garment states and its entry prefetch until the open ends.
struct ListsStage {
    vanilla: std::sync::Arc<ChaListCatalog>,
    ramp_png: Option<Vec<u8>>,
    mods_dir: PathBuf,
    mod_catalog: std::sync::Arc<ChaListCatalog>,
    guid_index: std::collections::HashMap<String, PathBuf>,
    selected_clothes: Option<Vec<SelectedClothes>>,
    selected_top_subparts: Option<Vec<SelectedTopSubpart>>,
    // The worn clothes' state values (`state_types`, `requested_states`, `reference_flags`, `resolved_states`, the two
    // `linked_not_*` and `selected_top_type`) are NOT returned: their consumer is this stage itself, which sets them on
    // the session (`set_session_clothes_states`) and writes `resolved_states` into the manifest, then hands back the
    // scope that keeps them applied (`clothes_scope`). Returning them as well was surplus from the 2b refactor
    // (`2f70a89d3`) and nothing ever read them.
    selected_hair_gloss: Option<(Vec<u8>, crate::unity::TextureSampling)>,
    clothes_scope: crate::unity::ClothesStatesScope,
    prefetch_guard: PrefetchGuard,
}

/// `OK_GUID_GEN=1`: for each GUID the card names, whether the archive we took declares the card's own game.
///
/// The fourth kind of gap. Three are known and each looks different on screen -- a missing part, a fall back to
/// the vanilla mesh, a failed open -- and this one looks like **none** of them: a body (or any part) that is
/// drawn, and is not the one the card asked for, because two generations' archives can carry the same package
/// GUID, the same body GUIDs and the same bundle paths, and `mods_index.db` has **no generation column**
/// (`modsindex.rs` schema) so it answers with whichever one it indexed. Every "missing" ruler says nothing:
/// `open error` 0, `missing mod part` no hit, `OKMODS unanswered` 0 (2026-12-08, the two KK `UncensorSelector`
/// archives of this tree). So the instrument has to be this line; nothing below reads it.
///
/// **It does not report the same moment for the two kinds of open**, and the fields say which:
/// - `replay=1` -- an OK card: `guid_index` came from the answers its conversion recorded
///   (`mods.rs` `tree_answers::lookup_covered("guids", ...)`), so the archive named here is the one chosen **on
///   conversion day**, not today's. Its manifest is **not read** (an OK card's open reads nothing of the tree),
///   so every row is `games=(not read)` and the generation question is open for that card.
/// - `replay=0` -- an original card with the game, which is also what a conversion records: today's state.
///
/// `same + other + universal + both + unknown + unread == guids` always, and the non-`same` rows are listed in
/// full (a card names tens of GUIDs, not thousands, so there is no cap to lie about).
///
/// **Its key is `<game>`, and the key is often absent**: of the 26 GUIDs of one original card here, 25 archives
/// declare no game at all (`universal`), so the line can only ever judge the archives that declare one. What it
/// does judge is the case it was built for: `[KK]`/`[KKS] [Female]EV_MuscleBody`, `KK_`/`KKS_UncensorSelector
/// Base` and the two `[DeathWeasel] SoS Uncensor v1.3` copies each declare `Koikatsu` vs `Koikatsu Sunshine`,
/// so a card taking the wrong one of those reads `other-generation` (2026-12-08).
fn report_guid_generations(card: Option<&CardInfo>, guid_index: &std::collections::HashMap<String, PathBuf>) {
    if std::env::var("OK_GUID_GEN").as_deref() != Ok("1") { return; }
    let Some(card) = card else { return };
    let card_kk = crate::card::marker_is_kk(&card.marker);
    // Replaying a card's recorded answers: reading an archive here would be the tree read an OK card may never do.
    let replay = crate::tree_answers::table().is_some();
    let (mut same, mut other, mut universal, mut both, mut unknown, mut unread) = (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    let mut rows: Vec<String> = Vec::new();
    let mut guids: Vec<&String> = guid_index.keys().collect();
    guids.sort();
    for guid in guids {
        let zip = &guid_index[guid];
        if replay { unread += 1; continue; }
        let games = crate::mods::archive_games(zip);
        let names: Vec<&str> = games.iter().map(String::as_str).collect();
        // `manifest_games_allow` is Sideloader's own test, and an empty list passes both, so ask it twice and
        // let the empty case fall out as `universal` rather than guessing a generation for it.
        let (ours, theirs) = (crate::mods::manifest_games_allow(&names, card_kk),
            crate::mods::manifest_games_allow(&names, !card_kk));
        // Five named buckets, not one `bad`: `[SAC] Uncensor Selector Pack` names BOTH generations (a legitimate
        // dual-generation archive, nothing to report) and `[HarvexARC]MatCap Shader` names NONE, so folding
        // either into "unknown" would put an authorised archive next to a real one (2026-12-08).
        let verdict = if games.is_empty() { universal += 1; "universal" }
            else if ours && !theirs { same += 1; "same" }
            else if theirs && !ours { other += 1; "other-generation" }
            else if ours && theirs { both += 1; "both-generations" }
            // A spelling neither list knows, or a third game's archive.
            else { unknown += 1; "unknown-game" };
        if verdict != "same" {
            // Every line carries the `ok-extract:` prefix: the bulk runner's capture is a white-list of prefixes
            // and counts the rest only as "carried none of them" (`ok_cards.lua verify --stderr-prefix`).
            rows.push(format!("ok-extract: OKGUIDGEN guid={guid} archive={} games=[{}] verdict={verdict}",
                zip.display(), games.join(",")));
        }
    }
    let summary = format!("ok-extract: OKGUIDGEN card={} replay={} recording={} guids={} same={same} other={other} universal={universal} both={both} unknown={unknown} unread={unread} rows={}",
        if card_kk { "kk" } else { "kks" }, u8::from(replay), u8::from(crate::tree_answers::recording()), guid_index.len(),
        // Under replay there is nothing per GUID to judge, so there are no rows at all rather than a wall of
        // `(not read)`: a reader who sees none must not read that as "every archive matched".
        if replay { "none (replaying: no archive read)".to_owned() } else { rows.len().to_string() });
    // This stage runs once per outfit opened (42 times in one `--oklib strict-check` of C001), and the card's
    // resolve list does not vary by outfit, so the same report would be printed 42 times and a bulk runner's
    // per-card line cap would then truncate it. Each DISTINCT report is printed once per process; silence after
    // the first means "nothing new", and the suffix says so, so nobody reads one line as "only one outfit asked".
    static SEEN: std::sync::Mutex<Option<std::collections::HashSet<String>>> = std::sync::Mutex::new(None);
    let report = std::iter::once(summary.clone()).chain(rows.iter().cloned()).collect::<Vec<_>>().join("\n");
    {
        let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
        if !seen.get_or_insert_with(Default::default).insert(report) { return; }
    }
    eprintln!("{summary} (distinct reports only; this stage runs once per outfit)");
    for row in rows { eprintln!("{row}"); }
}

/// The lists, the mods catalogue and the card's GUIDs; the worn clothes and their states; the entry prefetch.
fn lists_stage(game_root: &Path, parsed_card: &mut Option<CardInfo>, outfit: i32, out_dir: Option<&Path>,
    manifest: &mut Manifest) -> Result<ListsStage, String> {
    let t_sub = Instant::now();
    let vanilla = crate::list::load_characustom_dir_shared(&game_root.join("abdata/list/characustom"));
    // `OK_DEBUG_CATALOG` had call sites only inside the *mods* catalogue builders, so asking it about a
    // category whose rows are vanilla printed nothing at all -- and nothing is what "this category has
    // no such rows" looks like (2026-12-05, asking for the 105/107 `Sex` census).
    crate::list::debug_catalog("vanilla", &vanilla);
    profile_tick("lists: vanilla", t_sub);
    let t_sub = Instant::now();
    let ramp_png = configured_ramp_png(game_root, &vanilla);
    // **One line, unconditional**: the eyeline/kage/mayuge family shades *only* through `N·L -> _RampG`, so
    // this texture is the whole shading of those parts -- and `_RampG` has no declared default there, so
    // "absent" is not "white" but the cooked parent's (0,0,0,0) stand-in. A size and a profile is what lets
    // this be compared with the original's in a message instead of in a picture.
    crate::material_editor::report_ramp_profile("session", ramp_png.as_ref());
        if let Some(c) = parsed_card.as_ref() { crate::material_editor::report_card_texture_sizes(c); }
        if let Some(c) = parsed_card.as_ref() { crate::material_editor::report_ksox_overlays(c); }
    profile_tick("lists: ramp", t_sub);
    if std::env::var("OK_DUMP_HAIR_INPUTS").as_deref() == Ok("1")
        || std::env::var("OK_DUMP_MATERIAL_INPUTS").as_deref() == Ok("1") {
        if let (Some(dir), Some(bytes)) = (out_dir, ramp_png.as_deref()) {
            std::fs::write(dir.join("toon-ramp.png"), &*crate::teximg::as_png(bytes)).map_err(|e| e.to_string())?;
        }
    }
    eprintln!("ok-extract: global toon ramp bytes={}", ramp_png.as_ref().map_or(0, Vec::len));
    let mods_dir = game_root.join("mods");
    let t_sub = Instant::now();
    let guid_index: std::collections::HashMap<String, PathBuf> = parsed_card
        .as_ref()
        .map(|c| {
            if c.resolves.is_empty() {
                Default::default()
            } else {
                // **Ask with the GUIDs the card itself wrote.** This set is a question an OK card records
                // (`okstrict`/`tree_answers`); a GUID that `<migrationInfo>` moved must still be asked under its old
                // name, or the question no longer matches the recorded one and the card fails to open with
                // `okLt guids (…, never asked: …)` -- which is what the migration did to `klara.png` on 2026-12-17
                // (`enimaroah.TwilekHead -> yamadamod.nohairB`), the same trap as the uncensor GUIDs on 2026-11-19.
                let wanted: std::collections::HashSet<String> = c.resolves.iter()
                    .map(|r| r.migrated_from.clone().unwrap_or_else(|| r.mod_id.clone())).collect();
                let mut found = crate::mods::find_guids(&mods_dir, Some(&wanted));
                // The archives the migrations point at, by point query, so they are reachable without changing the
                // question above. **Never while opening an OK card**: its pack already holds the data recorded under
                // the new GUID, and asking anything else of the tree there is itself a gap
                // (`UNMEMOIZED ParsedBundle::with_...`, which is what this loop first produced).
                for r in c.resolves.iter().filter(|r| r.migrated_from.is_some() && crate::okstrict::active().is_none()) {
                    if found.contains_key(&r.mod_id) { continue; }
                    if let Some(p) = crate::modsindex::guid_archive(&mods_dir, &r.mod_id) {
                        found.insert(r.mod_id.clone(), p);
                    }
                }
                found
            }
        })
        .unwrap_or_default();
    if let Some(card) = parsed_card.as_mut() { crate::mods::unmake_unplaced_migrations(card, &guid_index); }
    report_guid_generations(parsed_card.as_ref(), &guid_index);
    // Resolve the list entries before creating body masks or reading prefab
    // variants. The game derives state availability and linked clothing from
    // these entries before DrawClothes, including for clothes later hidden.
    profile_tick("lists: guids", t_sub);
    check_preempted()?; // a background warm gives way to the card the user opens
    let t_sub = Instant::now();
    // The card's own zipmods first, the whole tree only if a lookup misses them (list.rs `ChaListCatalog::deferred`).
    // Merging the catalogues of every archive under mods/ costs about 1.3 s of every original-card open on this
    // machine, with the sqlite cache or without it, and a card's questions are nearly all about the archives it names
    // (2026-11-18, the user: reading an original card should not read every mod, only the mods it uses). Answers do
    // not change: a miss still reaches the whole tree. OK_WHOLE_MODS_CATALOGUE=1 goes back to building it up front.
    // Since 2026-11-22 "the whole tree" of an original card's open is its narrow view (gamefs::NarrowMods: the shared
    // mods and the archives it needs), so a miss reads only those too.
    //
    // The archives are `guid_index` above, never a lookup of its own: an OK card answers only the questions its
    // conversion recorded (okstrict / tree_answers), so asking `find_guids` with a different GUID set -- the
    // body/penis/balls uncensor GUIDs added to the resolve list -- was a question no card had an answer for, and
    // every OK card that names a mod stopped opening with "okLt guids ..." (2026-11-19, crowd_C090 in the reader).
    // Only an original card: an OK card's open reads nothing of the mods tree at all (okstrict.rs), and its
    // catalogue is its own recorded answers -- reading even the archives it names is a gap ("GAMEFS zip mods/...").
    let mod_catalog_shared = if std::env::var_os("OK_WHOLE_MODS_CATALOGUE").is_none()
        && parsed_card.is_some() && crate::okstrict::active().is_none() {
        let mut zips: Vec<PathBuf> = guid_index.values().cloned().collect();
        zips.sort();
        zips.dedup();
        crate::list::card_mods_catalog(&mods_dir, &zips)
    } else {
        crate::list::load_mods_catalog_shared(&mods_dir)
    };
    let mod_catalog = &*mod_catalog_shared;
    profile_tick("lists: mods catalog", t_sub);
    check_preempted()?; // a background warm gives way to the card the user opens
    let t_sub = Instant::now();
    let selected_clothes = parsed_card.as_ref().map(|card|
        select_card_clothes(card, outfit, &vanilla, &mod_catalog, &guid_index));
    profile_tick("lists: select clothes", t_sub);
    let selected_top_type: i32 = selected_clothes.as_ref()
        .and_then(|slots| slots[0].as_ref())
        .and_then(|(entry, _, _)| entry.info("Kind").parse().ok()).unwrap_or(0);
    let selected_top_subparts = parsed_card.as_ref().map(|card|
        select_card_top_subparts(card, outfit, selected_top_type,
            &vanilla, &mod_catalog, &guid_index));
    if let Some(card) = parsed_card.as_ref() {
        // Each gap carries WHY it is one (`classify_reasons`, point queries only), because "this part is missing"
        // and "the mod you lack is X" and "that mod has no such id" and "we failed to draw it" are four different
        // things to the player, and only the last is ours to fix.
        let mut gaps = crate::outfit_gaps::of_outfit(card, outfit, &vanilla, mod_catalog, &guid_index);
        crate::outfit_gaps::classify_reasons(game_root, &mut gaps, mod_catalog, &guid_index);
        crate::outfit_gaps::log("opening", outfit, &gaps);
    }
    let mut state_types = std::array::from_fn(|kind| selected_clothes.as_ref()
        .and_then(|slots| slots[kind].as_ref())
        .and_then(|(entry, _, _)| entry.info("StateType").trim().parse::<u8>().ok()));
    let linked_not_bot = selected_clothes.as_ref().and_then(|slots| slots[0].as_ref())
        .is_some_and(|(entry, _, _)| entry.info("Coordinate").trim() == "2");
    let linked_not_shorts = selected_clothes.as_ref().and_then(|slots| slots[2].as_ref())
        .is_some_and(|(entry, _, _)| entry.info("Coordinate").trim() == "2");
    let requested_states = crate::unity::requested_clothes_states();
    let mut reference_flags = [false; 4];
    if requested_states != [0; 9] {
        if let Some(slots) = selected_clothes.as_ref() {
            reference_flags = selected_clothes_reference_flags(game_root, slots)?;
            let top_not_bra = slots[0].as_ref()
                .is_some_and(|(entry, _, _)| entry.info("NotBra").trim() == "1");
            let sub_not_bra: [Option<bool>; 2] = std::array::from_fn(|kind|
                selected_top_subparts.as_ref()
                    .and_then(|sub| sub[kind].as_ref())
                    .and_then(|(_, entry, _, _)|
                        (!is_dummy_part(&entry.main_data, Some(&entry.name)))
                            .then(|| entry.info("NotBra").trim() == "1")));
            let not_bra = match selected_top_type {
                1 => sub_not_bra[0].unwrap_or(top_not_bra),
                2 if sub_not_bra.iter().any(Option::is_some) =>
                    sub_not_bra.iter().any(|value| *value == Some(true)),
                _ => top_not_bra,
            };
            state_types = adjust_clothes_state_types(
                state_types, reference_flags, not_bra, linked_not_shorts);
        }
    }
    let resolved_states = resolve_clothes_states(
        requested_states, state_types,
        linked_not_bot, linked_not_shorts);
    let _clothes_scope = crate::unity::set_session_clothes_states(resolved_states);
    manifest.clothes_states = resolved_states;
    // Whatever way this extraction ends (an error, a preempted background open), its helpers finish before it
    // returns, while its card pack is still mounted.
    let _prefetch_guard = PrefetchGuard;
    // Predict the hair/accessory (KKEx resolves) and clothing items the item passes extract, with the same
    // filters, lookups and shake switches, and start extracting them on helper threads now (`prefetch_entries`),
    // so they run while this thread builds the body, face and uncensor parts.
    if let Some(card) = parsed_card.as_ref() {
        let want_outfit = outfit_prefix(outfit);
        let mut items: Vec<(Option<PathBuf>, ListEntry, bool)> = Vec::new();
        let mut lists: std::collections::HashMap<String, std::sync::Arc<ChaListCatalog>> = std::collections::HashMap::new();
        let mut seen = std::collections::HashSet::new();
        // A garment-state variant does not extract the hair and accessories (extract_session_from_info).
        let hair_and_accessories = !crate::state_variant_open() && !crate::looks::only_her();
        for resolve in card.resolves.iter().filter(|_| hair_and_accessories) {
            if !is_mesh_category(resolve.category_no) { continue; }
            let p = resolve.property.to_ascii_lowercase();
            if p.contains("outfit") && !p.contains(&want_outfit) { continue; }
            let role = role_for_category(resolve.category_no, &resolve.property);
            if role.starts_with("clothes") || is_dummy_part("", Some(&resolve.name)) { continue; }
            if !seen.insert(format!("{}:{}:{}", resolve.category_no, resolve.slot, resolve.property)) { continue; }
            let zip_path = guid_path(&guid_index, &resolve.mod_id);
            let Some(entry) = lookup_entry(&vanilla, &mut lists, zip_path.map(|p| p.as_path()), &resolve.mod_id,
                resolve.category_no, resolve.slot, resolve.local_slot) else { continue };
            let shake = if role.starts_with("acc") {
                accessory_slot_from_property(&resolve.property).and_then(|s| card.accessory.get(s)).is_none_or(|p| !p.no_shake)
            } else {
                !(101..=104).contains(&resolve.category_no) || !card.hair_parts[(resolve.category_no - 101) as usize].no_shake
            };
            items.push((zip_path.cloned(), entry, shake));
        }
        if let Some(slots) = selected_clothes.as_ref().filter(|_| !crate::looks::only()) {
            for (kind, slot) in slots.iter().enumerate() {
                let Some((entry, _, zip_path)) = slot.as_ref() else { continue };
                if !crate::unity::clothes_kind_visible(kind, &manifest.clothes_states, manifest.shoes_type)
                    || is_dummy_part(&entry.main_data, Some(&entry.name)) { continue; }
                let zip = entry.extra.get("__zip").map(PathBuf::from).or_else(|| zip_path.clone());
                items.push((zip, entry.clone(), true));
            }
        }
        // Hair slots (ChaFileHair.parts), as the hair-slot pass looks them up.
        for (i, &hid) in card.hair_ids.iter().enumerate().filter(|_| hair_and_accessories) {
            if hid == 0 { continue; }
            let cat = 101 + i as i32;
            let resolve = card.resolves.iter().find(|r| r.names_card_id(hid) && (r.category_no == cat || (101..=104).contains(&r.category_no)));
            let (guid, zip_path) = resolve.map_or((String::new(), None), |r| (r.mod_id.clone(), guid_path(&guid_index, &r.mod_id).cloned()));
            let Some(entry) = lookup_entry(&vanilla, &mut lists, zip_path.as_deref(), &guid, cat, hid, hid) else { continue };
            if is_dummy_part(&entry.main_data, Some(&entry.name)) { continue; }
            items.push((zip_path, entry, !card.hair_parts[i].no_shake));
        }
        // Accessory slots without a KKEx resolve (the ChaFileAccessory.parts pass): vanilla id, else the mod list.
        let resolved_slots: std::collections::HashSet<usize> = card.resolves.iter()
            .filter(|r| is_mesh_category(r.category_no) && role_for_category(r.category_no, &r.property).starts_with("acc"))
            .filter(|r| { let p = r.property.to_ascii_lowercase(); !p.contains("outfit") || p.contains(&want_outfit) })
            .filter_map(|r| accessory_slot_from_property(&r.property)).collect();
        for (slot_i, a) in card.accessory.iter().enumerate().filter(|_| hair_and_accessories) {
            if a.type_id == 120 || !is_mesh_category(a.type_id) || resolved_slots.contains(&slot_i) { continue; }
            if !role_for_category(a.type_id, "").starts_with("acc") { continue; }
            let Some(entry) = vanilla.get(a.type_id, a.id).or_else(|| mod_catalog.get(a.type_id, a.id)).cloned() else { continue };
            if is_dummy_part(&entry.main_data, Some(&entry.name)) { continue; }
            let zip = entry.extra.get("__zip").map(PathBuf::from);
            items.push((zip, entry, !a.no_shake));
        }
        // The top's sailor/jacket subparts (the subclothes pass).
        if manifest.clothes_states[0] != 3 && !crate::looks::only() {
            for (_, entry, _, zip_path) in selected_top_subparts.iter().flatten().flatten() {
                if is_dummy_part(&entry.main_data, Some(&entry.name)) { continue; }
                let zip = entry.extra.get("__zip").map(PathBuf::from).or_else(|| zip_path.clone());
                items.push((zip, entry.clone(), true));
            }
        }
        let t_sub = Instant::now();
        prefetch_entries(game_root, items);
        profile_tick("lists: prefetch spawn", t_sub);
    }
    if std::env::var("OK_DIAG").is_ok() {
        eprintln!("ok-extract: clothes requested={requested_states:?} resolved={resolved_states:?} types={state_types:?} refs={reference_flags:?} notBot={linked_not_bot} notShorts={linked_not_shorts}");
    }
    let t_sub = Instant::now();
    let selected_hair_gloss = parsed_card.as_ref()
        .and_then(|card| selected_hair_gloss_texture(game_root, card, &vanilla, &mod_catalog, &guid_index));
    profile_tick("lists: hair gloss", t_sub);
    Ok(ListsStage { vanilla, ramp_png, mods_dir, mod_catalog: mod_catalog_shared, guid_index, selected_clothes,
        selected_top_subparts, selected_hair_gloss, clothes_scope: _clothes_scope,
        prefetch_guard: _prefetch_guard })
}

/// Renderers of a clothes prefab that a `ChaCopyBodyMaterial` component retargets (`unity::copy_body_material_targets`).
/// `Renderer.material =` replaces the first material only: later submeshes keep theirs.
fn note_copy_body_targets(out: &mut Vec<(String, Vec<String>, i32)>, meshes: &[ExtractedMesh], property: &str, targets: &[(i64, i32)]) {
    for mesh in meshes.iter().filter(|m| m.submesh_index == 0 && !m.renderer_names.is_empty()) {
        if let Some((_, queue)) = targets.iter().find(|(id, _)| mesh.renderer_ids.contains(id)) {
            out.push((property.to_string(), mesh.renderer_names.clone(), *queue));
        }
    }
}

/// `SetRenderQueue_Custom.m_queueDatas` of the head prefab, read from the bundle the head itself was built from.
/// `None` is "not known", not "the prefab has none": the base library serves that bundle as an `.okmodel` token
/// recorded before this query existed, so its Unity bytes are not here at all. A card that asks for the foreground
/// eyes then reads the installation's own copy of the bundle -- one real file read, and only for such a card --
/// rather than quietly drawing the eyes behind the hair. Every library built before 2026-11-25 lacks the query
/// (`--oklib models` listed no `foreground_render_queues` record), so without this an installed game answered
/// nothing either.
fn foreground_queues_of_head(src: &crate::unity::SourceBytes, prefab: &str, bundle: &Path, card: Option<&CardInfo>)
    -> Option<Vec<(String, Vec<(i32, i32, i32)>)>> {
    if let Some(found) = crate::unity::foreground_render_queues_recorded(src, prefab) {
        eprintln!("ok-extract: foreground render queues renderers={}", found.len());
        return Some(found);
    }
    if !card.is_some_and(|c| c.foreground_eyes == 2 || c.foreground_eyebrow == 2) {
        eprintln!("ok-extract: foreground render queues of {prefab} are not in the library's model for {} \
            (this card does not ask for them)", bundle.display());
        return None;
    }
    // Once per process per (bundle, prefab): reading the installation's own head bundle is a 42 MiB Unity parse,
    // and every card with the option on would otherwise pay it again.
    static READ: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, Option<Vec<(String, Vec<(i32, i32, i32)>)>>>>>
        = std::sync::OnceLock::new();
    let key = format!("{}|{prefab}", bundle.display());
    let cache = READ.get_or_init(Default::default);
    if let Some(hit) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(&key) { return hit.clone(); }
    let found = crate::gamefs::installation_source(bundle).map(|real| {
        let found = crate::unity::foreground_render_queues(&real, prefab);
        eprintln!("ok-extract: foreground render queues from the installation's {} renderers={}", bundle.display(), found.len());
        found
    });
    cache.lock().unwrap_or_else(|e| e.into_inner()).insert(key, found.clone());
    found
}

/// `ChaControl.SetForegroundEyesAndEyebrow`: the card's `foregroundEyes`/`foregroundEyebrow` are 0 (the player's
/// own config decides, and a fresh install has both off), 1 (off) or 2 (on). "On" makes
/// `ChaForegroundComponent.SetForeground` set `SetRenderQueue_Custom.isSetQueue`, which writes the prefab's
/// `m_queues` into each listed material's render queue instead of `m_queuesBackup`, so the eyes (or the eyebrow)
/// draw over the hair. Only a card that says 2 changes anything here: 0 and 1 keep what the prefab already gave us.
/// `queues` is what `foreground_queues_of_head` (or an OK card's own pack) answered: `None` for "not recorded and
/// not readable here", `Some([])` for a head prefab that genuinely carries no `SetRenderQueue_Custom`. Say which
/// rather than drawing the eyes behind the hair without a word.
fn apply_foreground_eyes(parts: &mut [crate::session::SessionPart],
    queues: Option<&[(String, Vec<(i32, i32, i32)>)]>, card: Option<&crate::card::CardInfo>) {
    let Some(card) = card else { return };
    let (eyes, eyebrow) = (card.foreground_eyes == 2, card.foreground_eyebrow == 2);
    // **Every renderer the component lists, before any gate.** `off` is `m_queuesBackup`, which is the queue the
    // prefab gives that material when the foreground switch is off -- so this line is the head prefab's own eye
    // layer order, which is what says whether the original draws the eye white over the iris or under it. Printed
    // outside the `== 2` gates on purpose: with the print inside them, a card whose `foregroundEyes` is 0 or 1
    // (the common case, and both of c07/c08) leaves no trace at all, and "the eyes got no queue" then reads the
    // same as "the loop skipped them" (2026-12-12).
    crate::profile::line(format!(
        "ok-extract: FGQUEUES card_eyes={} card_eyebrow={} renderers={:?}",
        card.foreground_eyes, card.foreground_eyebrow,
        queues.map(|q| q.iter().map(|(n, d)| format!("{n}={d:?}")).collect::<Vec<_>>())));
    if !eyes && !eyebrow { return; }
    let Some(queues) = queues else {
        eprintln!("ok-extract: foreground eyes={eyes} eyebrow={eyebrow} requested, but no SetRenderQueue_Custom \
            answer for this head: the base library's model for its bundle was converted before this query existed \
            and no installation here holds the bundle to read it from. Convert that bundle again \
            (ok-extract <game> --oklib convert <library> 8 bo_head_00.unity3d), or open with the game installed. \
            An OK card sealed before the query needs resealing instead (ok_cards.lua reseal)");
        return;
    };
    if queues.is_empty() {
        eprintln!("ok-extract: foreground eyes={eyes} eyebrow={eyebrow} requested but this head prefab carries no \
            SetRenderQueue_Custom component (nothing to switch: the original draws the eyes behind the hair too)");
        return;
    }
    let mut applied = 0;
    for (name, datas) in queues {
        // A part keeps the source mesh name (`SessionPart::from_mesh`), which is the component's GameObject name;
        // the `head_` prefix only exists in the OBJ file stems. The component's `id` is a material index.
        let want = name.clone();
        let is_eyebrow = name.eq_ignore_ascii_case("cf_O_mayuge");
        if is_eyebrow && !eyebrow { continue; }
        if !is_eyebrow && !eyes { continue; }
        // The component lists one entry per material of that renderer; the eye and eyebrow renderers each carry one
        // in the vanilla head, and a part does not keep its submesh index, so a renderer with several entries gets
        // the first one and says so instead of guessing which part is which material.
        let Some((_, on, off)) = datas.iter().min_by_key(|(id, _, _)| *id) else { continue };
        if datas.len() > 1 {
            eprintln!("ok-extract: foreground queue {name} has {} materials; applying the first ({on})", datas.len());
        }
        for part in parts.iter_mut().filter(|p| p.role == "head" && p.name.eq_ignore_ascii_case(&want)) {
            let Some(mat) = part.source_material.as_mut() else { continue };
            eprintln!("ok-extract: foreground queue {} {} -> {on}", part.name, off);
            mat.render_queue = *on as _;
            applied += 1;
        }
    }
    if applied == 0 {
        eprintln!("ok-extract: foreground eyes={eyes} eyebrow={eyebrow} matched no head part \
            (prefab renderers: {})", queues.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(","));
    }
}

/// `ChaCopyBodyMaterial.CopyMaterial` once the body's draw material is final (`ChaControl.customMatBody`).
fn apply_copy_body_material(parts: &mut [crate::session::SessionPart], targets: &[(String, Vec<String>, i32)]) {
    if targets.is_empty() { return; }
    // Diagnostic only: OK_SKIP_COPY_BODY_MATERIAL=1 leaves the targets as the prefab draws them, so the same build can
    // show the broken thighs (white faces between skin squares) next to the fixed ones.
    if std::env::var_os("OK_SKIP_COPY_BODY_MATERIAL").is_some() {
        crate::profile::line(format!("ok-extract: copy body material skipped (OK_SKIP_COPY_BODY_MATERIAL) targets={}", targets.len()));
        return;
    }
    // The body renderer is emitted first among the "body" parts (genitals follow it).
    let Some(body) = parts.iter().position(|p| p.role == "body") else { return };
    let body = parts[body].clone();
    for part in parts.iter_mut() {
        let Some((_, _, queue)) = targets.iter().find(|(prop, names, _)| part.source_property.as_deref() == Some(prop.as_str())
            && part.source_renderer_names == *names) else { continue };
        // **`profile::line`, not `ffi_log`: the channel decides which process the line exists in.**
        // `ffi_log` only calls a registered host callback (`ffi.rs:1569-1577`), so in `ok-extract.exe`
        // these two lines were never emitted at all -- and when this population had to be counted for the
        // `_NormalMapDetail` work, "0 lines over 101 OK cards" was an instrument that does not exist,
        // indistinguishable from "it never fires" (the liveness that caught it: another `ffi_log` line in
        // the same log, "OK card from OK data only", was also 0). `profile::line` is both channels at
        // once, so the host keeps its line and the CLI gains one.
        crate::profile::line(format!("ok-extract: copy body material -> {} ({:?}) queue={queue}", part.name, part.source_property));
        part.copy_body_material(&body, *queue);
    }
}

#[cfg(test)]
mod ex_type_door_tests {
    /// **A door with denominator 0 must still be shown to open, and shown not to open otherwise.**
    ///
    /// Both arms matter and the silent one matters more: a door that fires on every card is noise,
    /// and noise gets filtered, which is how a door stops being one. The loud arm is the only thing
    /// standing between "a card with an unsupported `exType` arrives" and "34 unported KK gates are
    /// all wrong at once and nothing says a word" (2026-12-04).
    #[test]
    fn the_unsupported_ex_type_door_opens_only_for_that_state() {
        let mut card = crate::card::CardInfo::default();
        assert_eq!(card.ex_type, 0, "a parsed card defaults to the supported state");
        assert!(super::unsupported_ex_type_warning(&card).is_none(),
            "an ordinary card must be silent, or the door is noise and will be filtered out");

        card.ex_type = 1;
        let warning = super::unsupported_ex_type_warning(&card)
            .expect("exType 1 must say so: this is the whole point of the door");
        assert!(warning.contains("UNSUPPORTED exType=1"), "{warning}");
        // It must name what will be wrong, not just that something is. A warning nobody can act on
        // reads like a log line and gets scrolled past.
        assert!(warning.contains("ordinary male"), "{warning}");
    }
}
#[cfg(test)]
mod me_body_normal_detail_tests {
    /// **The override branch must be observable, or choosing it is not a choice.**
    ///
    /// The body's `_NormalMapDetail` from the card takes
    /// `convert_runtime_normal_map_me_override(png, body_normal_flip_rows(true))`, the same branch
    /// `start_normal_job` takes for a MaterialEditor `_NormalMap`; a bundle texture takes
    /// `convert_runtime_normal_map`. If those two produced the same bytes, picking the override branch
    /// would be unobservable and a picture shot under it would say nothing about the branch -- the
    /// shape of the `KKForgeAlpha` switch the reader's parts never reached (AGENTS.md 2026-12-02).
    ///
    /// The input is deliberately **row-asymmetric**: a flip of a solid or vertically symmetric image
    /// is byte-identical to the original, so such an input would make this gate pass for free.
    #[test]
    fn the_override_and_bundle_detail_normal_conversions_differ() {
        let img = image::RgbaImage::from_fn(8, 6, |x, y| {
            image::Rgba([(x * 29 + y * 7) as u8, (y * 41 + 3) as u8, (x * 11 + 200) as u8,
                if y == 0 { 0 } else { 255 }])
        });
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .expect("the fixture encodes");
        // The fixture must itself be row-asymmetric, or the assertion below is vacuous. Compared as
        // **pixels**: the first version of this check compared the two PNG byte strings, and a
        // re-encode differs even when every pixel is identical, so it passed for a fully symmetric
        // fixture too -- a guard that can never fail (measured 2026-12-04, arm B).
        let pixels = |p: &[u8]| image::load_from_memory(p).expect("decodes").to_rgba8().into_raw();
        let flipped = crate::texture_bake::flip_png_v(&png).expect("the fixture flips");
        assert_ne!(pixels(&png), pixels(&flipped),
            "a vertically symmetric fixture would make this gate pass for free");

        let as_override = crate::clothes_texture::convert_runtime_normal_map_me_override(
            png.clone(), super::body_normal_flip_rows(true));
        let as_bundle = crate::convert_runtime_normal_map(png);
        assert_ne!(as_override, as_bundle,
            "the override and bundle conversions must differ, or the branch this landing takes is \
             unobservable and no picture can test it");
    }
}
