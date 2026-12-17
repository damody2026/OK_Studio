//! Meshes into place: writing and emitting parts, skinning, head onto body, attachment chains and accessory placement.
use super::*;

pub(crate) fn write_mesh(
    out_dir: &Path,
    file_stem: &str,
    mesh: &ExtractedMesh,
    tint: Option<[f32; 4]>,
) -> std::io::Result<(PathBuf, Option<String>)> {
    let safe: String = file_stem
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect();
    let path = out_dir.join(format!("{safe}.obj"));
    let obj = if mesh.obj.is_empty() {
        crate::unity::mesh_to_obj(&mesh.name, &mesh.positions, &mesh.uvs, &mesh.indices)
    } else {
        mesh.obj.clone()
    };
    std::fs::write(&path, obj)?;
    let tex = if let Some(png) = &mesh.texture_png {
        let bytes = tint
            .and_then(|c| crate::unity::tint_png(png, c))
            .unwrap_or_else(|| png.clone());
        let tp = format!("{safe}.png");
        std::fs::write(out_dir.join(&tp), &*crate::teximg::as_png(&bytes))?;
        Some(tp)
    } else {
        None
    };
    Ok((path, tex))
}

pub(crate) fn emit_part(
    out_dir: Option<&Path>,
    session_parts: &mut Vec<crate::session::SessionPart>,
    stem: &str,
    role: &str,
    mesh: &ExtractedMesh,
    blend: &str,
    unlit: bool,
) -> Result<(String, Option<String>), String> {let _spot=crate::profile::spot("emit_part");
    // **The four parts whose symptoms share one quantity.** With the configured ramp a hard step at 0.5, the
    // *extent* a shade colour is drawn over is exactly the set of vertices with `N·L < 0.5` -- so the forehead
    // being dark, the body's midline residual, the kage ring's reach and c12's whole eyebrow going lilac are
    // four readings of one number. Printed here, the source end for every one of them in a single open; the
    // delivered end comes from `ffi.rs`. Named parts only: a line per part would bury it.
    // Behind `OK_FACE_NORMALS=1`, which is the arm the shoot already sets for the per-region face read: `head`
    // covers every head detail, so unconditionally this would add ~18 lines to every card open.
    if std::env::var_os("OK_FACE_NORMALS").is_some() {
        let n = mesh.name.to_ascii_lowercase();
        if n.contains("eyeline_kage") || n.contains("mayuge") || role == "body" || role == "head" {
            crate::material_editor::report_ndotl_split(&mesh.name, "as_emitted", &mesh.normals);
            // The same quantity per window, so a shoot's upper/side/lower ratios have something to be set
            // against: the model predicts *where* the shade side sits, never how many pixels it covers.
            crate::material_editor::report_ndotl_windows(&mesh.name, "as_emitted", &mesh.positions, &mesh.normals);
        }
    }
    session_parts.push(crate::session::SessionPart::from_mesh(
        role, mesh, blend, unlit,
    ));
    // **What shade colour this part actually carries**, for the eye families only, and unconditional.
    // The runtime sets a MID's vectors from a `TMap<FName,…>` (`KKRuntimeSharedMaterial.cpp:512`), and `FName`
    // ignores case -- so `_ShadowColor` and `_shadowcolor` are **one key** there, and a part that delivers the
    // upper-case one lands in the lower-case slot of a family that declares only that spelling (the nine eye
    // families). The 27 case-sensitive comparisons fixed the uniform *matching*; they cannot separate two
    // spellings inside one FName-keyed map. So "which value did we hand over" is the question that decides
    // whether a KKUTSeyew kage reading the KK lilac came from us or from the parent's baked default -- and the
    // parent is baked once and never baked over (`PrepareRuntimeSharedMaterial.cpp:175`), so the two have
    // different fixes.
    // **After the push**, so `last()` is this part. My first version read it *before* the push, which printed the
    // previous part's value against this part's material -- an off-by-one that looked exactly like a real
    // defect (half the eye parts "delivering the wrong colour"). Verified by the lookup rule: `color()` falls
    // back case-insensitively (`unity.rs:620-626`), so a material carrying only `_shadowcolor` cannot produce
    // the grey fallback, which is what the bad reading claimed.
    if mesh.name.eq_ignore_ascii_case("cf_O_face") {
        // Where a KSOX overlay's rectangle actually sits on this head, read from the mesh rather than from a
        // UV-to-screen correspondence nobody has built. Outside the eye-family branch below on purpose: the
        // face is not in that family, and putting the call inside it would have printed nothing at all.
        crate::material_editor::report_face_uv_rect(mesh);
        // And the mask that `KKUTSProgram.inl:321-323` subtracts from the face's albedo, with the two
        // uniforms that scale it: that line is additive on the albedo, so a mask the original uses gently
        // (because its R adds back) bites at full strength here if `_notusetexspecular` never arrived.
        crate::material_editor::report_detail_mask("head", mesh);
        // And the face's own main texture, always (not behind an env var): this is the line that tells a
        // reader-side reading apart from a CLI one when "we changed it and the picture did not move".
        crate::material_editor::report_face_main_texture(mesh);
    }
    if let Some(sp) = session_parts.last() {
        let n = mesh.name.to_ascii_lowercase();
        if n.contains("eyeline") || n.contains("mayuge") || n.contains("hitomi") {
            crate::profile::line(format!(
                "ok-extract: EYEFAMILY part={} shader={:?} delivered _ShadowColor={:?} mat_shadowcolor={:?} \
                 mat_Color={:?}",
                mesh.name,
                mesh.mat.as_ref().map(|m| m.shader.clone()),
                sp.shadow_color,
                mesh.mat.as_ref().and_then(|m| m.color("_shadowcolor")),
                mesh.mat.as_ref().and_then(|m| m.color("_Color"))));
            // **The exact spelling the asset serializes, next to the shader that is on it now.**
            // Unity resolves a shader property by its exact name: a material serializing `_ShadowColor` while
            // its current shader declares `_shadowcolor` holds an *orphaned* value, and the original then shows
            // the shader's declared default instead. Our `color()` falls back case-insensitively
            // (`unity.rs:620-626`), so we would resurrect that orphan and deliver it as the shade colour --
            // which is the shape of the one fixed lilac seen across every brow and kage, since
            // `M_KKUTSEyeWhite_Flat` declares white (`KKUTSEyeWhiteBindings.inl:237`) and the lilac is
            // `ForgeEyeWhiteLod`'s declared value. This line tells the two apart, so it prints every spelling
            // the asset actually has rather than one lookup's answer.
            if let Some(m) = mesh.mat.as_ref() {
                let mut spellings = String::new();
                for (k, v) in &m.colors {
                    if k.eq_ignore_ascii_case("_shadowcolor") {
                        spellings.push_str(&format!(" exact={k:?}={:?}", [v[0], v[1], v[2]]));
                    }
                }
                crate::profile::line(format!(
                    "ok-extract: EYECASE part={} material={} shader={} shadowcolor spellings:{}",
                    mesh.name, m.name, m.shader,
                    if spellings.is_empty() { " none (the shader's declared default applies)".to_string() }
                    else { spellings }));
                // **What the clip actually compares -- written out at length because this interface has now
                // misled two people independently.** `_AlphaOptionCutoff` does NOT clip against `_Alpha`:
                // the comparison is **min(`_MainTex`.a, the mask) against `_Cutoff`** (xukmi/MainAlphaPlus,
                // Vanilla Plus **1.7.2**, FORWARD = pass 2, the 403-line fragment variant, `discard_nz`).
                // So a fragment with `_Alpha` = 0 is **not** discarded: it still writes depth, with the write
                // driven by `_AlphaOptionZWrite` (1 when the material is silent) -- and that is exactly the
                // mechanism behind the original's eye white "drawn, invisible, and still occluding the iris".
                // An earlier version of this comment claimed `_Alpha` 0 + ZWrite 1 + Cutoff 0 had to hold
                // *together*; the coordinator reached the same wrong coupling from the property's NAME on the
                // same day without having read it. Two people inferring the same wrong thing is not
                // carelessness, it is the naming -- hence this length (2026-12-12).
                // These are THIS card's material values, not the shader's defaults, so a fix must follow the
                // source value rather than hard-code one. `_Color` is not the property to read: `MainAlphaPlus`
                // does not declare one, so reading it answers "absent", which reads like "no mechanism here".
                let zwrite = m.float("_AlphaOptionZWrite").unwrap_or(1.0);
                let cutoff = m.float("_Cutoff");
                crate::profile::line(format!(
                    "ok-extract: EYEDEPTH part={} material={} shader={} _Alpha={:?} _AlphaOptionZWrite={:?} \
                     _AlphaOptionCutoff={:?} _CullOption={:?} _Cutoff={:?} _alpha_a={:?} _alpha_b={:?} \
                     verdict=writes_depth:{} where_min(_MainTex.a,mask)>{} (zwrite_in_force={})",
                    mesh.name, m.name, m.shader,
                    m.float("_Alpha"), m.float("_AlphaOptionZWrite"), m.float("_AlphaOptionCutoff"),
                    m.float("_CullOption"), cutoff, m.float("_alpha_a"), m.float("_alpha_b"),
                    if zwrite != 0.0 { "yes" } else { "no" },
                    cutoff.unwrap_or(0.5),
                    if m.float("_AlphaOptionZWrite").is_some() { "material" } else { "default-1" }));
            }
        }
    }
    if let Some(dir) = out_dir {
        let (p, tex) = write_mesh(dir, stem, mesh, None).map_err(|e| e.to_string())?;
        // Optional source-input audit. These are the exact PNG bytes handed
        // to the session shader path, beside the exported mesh/albedo. Keep
        // them out of normal exports to avoid duplicating large textures.
        if std::env::var("OK_DUMP_MATERIAL_INPUTS").as_deref() == Ok("1")
            || (std::env::var("OK_DUMP_HAIR_INPUTS").as_deref() == Ok("1")
                && (mesh.hair_shader_hint || mesh.mat.as_ref().is_some_and(|m|
                    is_native_hair_shader(&m.shader))))
        {
            for (suffix, bytes) in [
                ("color-mask.png", mesh.color_mask_png.as_deref()),
                ("detail-mask.png", mesh.detail_mask_png.as_deref()),
                ("hair-gloss.png", mesh.hair_gloss_png.as_deref()),
            ] {
                if let Some(bytes) = bytes {
                    std::fs::write(p.with_extension(suffix), &*crate::teximg::as_png(bytes)).map_err(|e| e.to_string())?;
                }
            }
            if std::env::var("OK_DUMP_MATERIAL_INPUTS").as_deref() == Ok("1") {
                let mut inputs = std::collections::BTreeMap::new();
                for (property,bytes) in [("_MainTex",&mesh.texture_png),("_ColorMask",&mesh.color_mask_png),
                    ("_DetailMask",&mesh.detail_mask_png),("_LineMask",&mesh.line_mask_png),
                    ("_AlphaMask",&mesh.alpha_mask_png),("_NormalMap",&mesh.normal_map_png),("_HairGloss",&mesh.hair_gloss_png)] {
                    if let Some(bytes)=bytes {let file=p.with_extension(format!("shader-{property}.png"));
                        std::fs::write(&file,&*crate::teximg::as_png(bytes)).map_err(|e|e.to_string())?;
                        inputs.insert(property.to_string(),file.file_name().unwrap().to_string_lossy().into_owned());}
                }
                // The session table is the exact set handed to native shaders,
                // including ME replacements. Null shader defaults stay absent.
                for (property, bytes) in &session_parts.last().unwrap().shader_textures {
                    if !property.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                        return Err(format!("Unsafe shader input property: {property}"));
                    }
                    let file = p.with_extension(format!("shader-{property}.png"));
                    std::fs::write(&file, &*crate::teximg::as_png(bytes)).map_err(|e| e.to_string())?;
                    inputs.insert(property.clone(), file.file_name().unwrap().to_string_lossy().into_owned());
                }
                let audit = serde_json::json!({"mesh":mesh.name,"role":role,"material":mesh.mat,
                    "shader_inputs":inputs,"runtime_textures":mesh.runtime_textures,
                    "global_ramp":"toon-ramp.png","scope":"session PNG inputs, not GPU mip or final colour parity"});
                std::fs::write(p.with_extension("material-inputs.json"),serde_json::to_vec_pretty(&audit).map_err(|e|e.to_string())?)
                    .map_err(|e|e.to_string())?;
            }
        }
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("{stem}.obj"));
        Ok((name, tex))
    } else {
        Ok((format!("{stem}.obj"), None))
    }
}

pub(crate) fn pick_path<'a>(
    meshes: &'a [ExtractedMesh],
    want: &str,
    pid: i64,
) -> Option<&'a ExtractedMesh> {
    meshes
        .iter()
        .find(|m| m.path_id == pid && m.name.eq_ignore_ascii_case(want))
        .or_else(|| meshes.iter().find(|m| m.path_id == pid))
}

pub(crate) fn skin_mesh(mesh: &mut ExtractedMesh, skel: &crate::pose::Skeleton) -> bool {
    skin_mesh_impl(mesh,skel,true)
}
pub(crate) fn skin_mesh_geometry(mesh:&mut ExtractedMesh,skel:&crate::pose::Skeleton)->bool {
    skin_mesh_impl(mesh,skel,false)
}
pub(crate) fn skin_mesh_impl(mesh:&mut ExtractedMesh,skel:&crate::pose::Skeleton,emit_obj:bool)->bool {let _spot=crate::profile::spot("rig: skin_mesh");
    let ln = mesh.name.to_ascii_lowercase();
    // Unity skins every renderer with its authored weights. Classifying by
    // asset name made mod hair such as `35_mesh` take the old repair/prune/
    // spike path and shifted its game-dump bounds by 16 mm. Use the same LBS
    // rule for all card meshes, regardless of name or source category.
    let sm = std::env::var("OK_SMOOTH")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(0);
    crate::pose::smooth_weights(mesh, sm);
    // Unity: pal = bone.localToWorld * mesh.bindPose. Never require
    // bind_poses.len() >= worlds.len() ??o_body_a is 100 binds / 101 SMR bones
    // and falling back to inv(rest) made pal = I (raw mesh, head/body split).
    let n = if !mesh.bind_poses.is_empty() {
        mesh.bind_poses.len().min(skel.worlds.len())
    } else {
        skel.worlds.len().min(skel.rest.len())
    };
    if n == 0 || mesh.weights.is_empty() {
        return false;
    }
    if mesh.rest_positions.len() != mesh.positions.len() {
        mesh.rest_positions = mesh.positions.clone();
    }
    // The eyeline parts' geometry, under `OK_EYELINE`. Why this and not a screen shot: the other line
    // compared both eyeline `_MainTex`s against the original's pixel for pixel and found max alpha
    // diff 0 with the A>128 band's edges identical on every column -- so the shape in the texture is
    // NOT where the measured 1-2 row difference comes from, and what is left is the mesh, the bone it
    // rides, or a shape key. All three are on this side and all three are in scope right here.
    //
    // The lowest y is called out because the symptom is one-sided: the band's upper edge lines up and
    // only the lower edge sits low. A bbox whose top matches and whose bottom does not is that
    // symptom in geometry; one that differs at both ends is a placement or scale difference instead,
    // and those are different cells.
    //
    // It sits HERE, before the `OK_SKINDIAG` block, on purpose: that block holds the sibling
    // `SKINNORMAL`/`SKINMAT` prints, and putting this one beside them made `OK_EYELINE=1` alone print
    // nothing at all -- a zero that looks exactly like "this part never reaches this function"
    // (2026-12-12).
    if std::env::var_os("OK_EYELINE").is_some() {
        let lower = mesh.name.to_ascii_lowercase();
        // `hitomi` rides along because of a separate question with the same shape: another line
        // measured about one screen row of sampling offset left on the iris at the correct gaze,
        // while our `st[3]` reproduces the original's to 5.7e-5. Both numbers can only be true if the
        // offset is not in `st[3]` -- and `apply_st` is `raw[1]*st[1] + st[3]`, so `st[3]` is an
        // ADDITIVE offset in UV units. That makes the mesh's own UV span the thing to measure next,
        // because "one row" is only comparable once it is expressed in those same units.
        if lower.contains("eyeline") || lower.contains("namida") || lower.contains("hitomi") {
            let pts: &[[f32; 3]] =
                if mesh.rest_positions.is_empty() { &mesh.positions } else { &mesh.rest_positions };
            let which = if mesh.rest_positions.is_empty() { "positions" } else { "rest_positions" };
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for p in pts { for a in 0..3 { lo[a] = lo[a].min(p[a]); hi[a] = hi[a].max(p[a]); } }
            // Which bones actually carry it, by summed weight -- a part can list bones it never leans
            // on, so the ids alone would not say which transform matters.
            let mut acc: std::collections::BTreeMap<usize, f32> = Default::default();
            for (w, b) in mesh.weights.iter().zip(&mesh.bone_idx) {
                for k in 0..4 { if w[k].abs() > 1e-6 { *acc.entry(b[k] as usize).or_default() += w[k]; } }
            }
            let mut top: Vec<_> = acc.into_iter().collect();
            top.sort_by(|a, b| b.1.total_cmp(&a.1));
            let bones = top.iter().take(3).map(|(i, w)| {
                let name = skel.names.get(*i).map(|s| s.as_str()).unwrap_or("?");
                match skel.tfs.values().find(|t| t.name == name) {
                    Some(t) => format!("{name}(w {w:.3} scl {:.6},{:.6},{:.6} rot {:.6},{:.6},{:.6},{:.6})",
                        t.scale[0], t.scale[1], t.scale[2], t.rot[0], t.rot[1], t.rot[2], t.rot[3]),
                    None => format!("{name}(w {w:.3} <no tf>)"),
                }
            }).collect::<Vec<_>>().join(" | ");
            let shapes = mesh.blend_shapes.iter()
                .map(|(s, d)| format!("{s}:{}", d.len())).collect::<Vec<_>>().join(",");
            let colour = mesh.mat.as_ref().map_or("<no mat>".to_owned(), |m| {
                let mut v: Vec<_> = m.colors.iter().collect();
                v.sort_by(|a, b| a.0.cmp(b.0));
                format!("shader={} {}", m.shader, v.iter()
                    .map(|(k, c)| format!("{k}=({:.4},{:.4},{:.4},{:.4})", c[0], c[1], c[2], c[3]))
                    .collect::<Vec<_>>().join(" "))
            });
            // The UV box and, from it, the v span: `st[3]` is added straight onto `raw[1]*st[1]`
            // (`eye_gaze::apply_st`), so a screen-row offset only becomes comparable to a `st[3]`
            // residual once it is divided by this span.
            let (mut ulo, mut uhi) = ([f32::MAX; 2], [f32::MIN; 2]);
            for uv in &mesh.uvs { for a in 0..2 { ulo[a] = ulo[a].min(uv[a]); uhi[a] = uhi[a].max(uv[a]); } }
            let uv_box = if mesh.uvs.is_empty() { "<no uvs>".to_owned() } else {
                format!("u[{:.6},{:.6}] v[{:.6},{:.6}] span=({:.6},{:.6})",
                    ulo[0], uhi[0], ulo[1], uhi[1], uhi[0] - ulo[0], uhi[1] - ulo[1])
            };
            crate::profile::line(format!(
                "ok-extract: EYELINE {} verts={} from={which} \
                 bbox=([{:.6},{:.6}] [{:.6},{:.6}] [{:.6},{:.6}]) lowest_y={:.6} \
                 uv=({uv_box}) uvs={} \
                 bones=[{bones}] blend_shapes={}[{shapes}] mat=({colour})",
                mesh.name, pts.len(),
                lo[0], hi[0], lo[1], hi[1], lo[2], hi[2], lo[1],
                mesh.uvs.len(), mesh.blend_shapes.len()));
        }
    }
    let posed = skel.worlds[..n].to_vec();
    if std::env::var("OK_BONEDIAG").is_ok() && ln.starts_with("o_body_") {
        let mut out = String::new();
        for (i, w) in posed.iter().enumerate() {
            let nm = skel.names.get(i).cloned().unwrap_or_default();
            if nm.is_empty() {
                continue;
            }
            out.push_str(&format!("{nm} {:.6} {:.6} {:.6}\n", w[0][3], w[1][3], w[2][3]));
        }
        let _ = std::fs::write(crate::dump_path("our_bones.txt"), out);
        let mut loc = String::new();
        for t in skel.tfs.values() {
            let par = t
                .parent
                .and_then(|p| skel.tfs.get(&p))
                .map(|p| p.name.clone())
                .unwrap_or_default();
            loc.push_str(&format!(
                "{} {:.6} {:.6} {:.6} {:.6} {:.6} {:.6} {:.6} {:.6} {:.6} {:.6} {}\n",
                t.name, t.pos[0], t.pos[1], t.pos[2], t.rot[0], t.rot[1], t.rot[2], t.rot[3],
                t.scale[0], t.scale[1], t.scale[2], par
            ));
        }
        let _ = std::fs::write(crate::dump_path("our_bone_locals.txt"), loc);
    }
    let binds = if mesh.bind_poses.len() >= n {
        mesh.bind_poses[..n].to_vec()
    } else {
        crate::pose::binds_from_rest(&skel.rest[..n])
    };
    if binds.len() != posed.len() {
        return false;
    }
    if std::env::var("OK_SKINDIAG").is_ok()
        && (ln.contains("cf_o_face") || ln.contains("hair_f_04_00"))
    {
        let s_b = crate::pose::world_scale_pub(&binds[0]);
        let s_p = crate::pose::world_scale_pub(&posed[0]);
        let sm = crate::pose::mat_mul_pub(&posed[0], &binds[0]);
        let s_m = crate::pose::world_scale_pub(&sm);
        let pp = crate::pose::mat_pos(&posed[0]);
        eprintln!(
            "SKINDIAG {} n={n} bind0s=({:.4},{:.4},{:.4}) p0=({:.4},{:.4},{:.4}) ps=({:.4},{:.4},{:.4}) sm=({:.4},{:.4},{:.4})",
            mesh.name,
            s_b[0], s_b[1], s_b[2],
            pp[0], pp[1], pp[2],
            s_p[0], s_p[1], s_p[2],
            s_m[0], s_m[1], s_m[2]
        );
    }
    let Some(mut pos) = (if std::env::var("OK_DQS").is_ok() {
        crate::pose::skin_positions_dqs(mesh, &posed, &binds)
    } else {
        crate::pose::skin_positions(mesh, &posed, &binds)
    }) else {
        return false;
    };
    // Eye white as well as iris: the pair is the point. `rest` is the source mesh's own vertices in bind
    // space, so if the two parts' rest z already interleave, the interleaving is the ORIGINAL asset's and
    // not something our placement introduced; `skin` is after our bind poses and bone worlds, so a
    // difference between the two columns is ours. Only `hitomi` matched before, which left the diagnostic
    // unable to answer the one question it exists for (2026-12-12).
    // `cf_O_face` is in the gate because the thing that draws the iris's top edge turned out not to be
    // the eyeline but the upper EYELID, which lives on the face mesh: the original's upper edge reads
    // 829-831 across nearly every column (flat => a lid), while the curved lower edge is the iris itself.
    // Without the face mesh here, the only parts we could measure were the two that do NOT draw that
    // edge. Note the cost: this mesh has thousands of vertices, so the `OK_SKINREST` dump below writes
    // one very long line for it -- that is why it sits behind a second env var and is meant for an
    // offline pass, never for a normal run (2026-12-12).
    if std::env::var("OK_SKINDIAG").is_ok()
        && (ln.contains("hitomi")
            || ln.contains("sirome")
            || ln.contains("eyeline")
            || ln.contains("cf_o_face"))
    {
        let (r0, r1) = crate::pose::aabb(&mesh.rest_positions);
        let (s0, s1) = crate::pose::aabb(&pos);
        eprintln!(
            "SKINDIAG {} rest x[{:.4},{:.4}] y[{:.4},{:.4}] z[{:.4},{:.4}] -> skin x[{:.4},{:.4}] y[{:.4},{:.4}] z[{:.4},{:.4}]",
            mesh.name,
            r0[0], r1[0], r0[1], r1[1], r0[2], r1[2],
            s0[0], s1[0], s0[1], s1[1], s0[2], s1[2]
        );
        // The rest vertices themselves, not just their box. An AABB cannot answer "how far above the iris
        // does the eyeline reach", because the eyeline spans both eyes and its highest point may be a lash
        // tip nowhere near the iris -- and that was the stated limit of the span-ratio reading. Printed for
        // the matched eye parts only, so the offline pass can restrict each part to the iris's own lateral
        // span and compare the same restricted quantity in rest space and in skin space (2026-12-12).
        if std::env::var("OK_SKINREST").is_ok() {
            let dump = |tag: &str, ps: &[[f32; 3]]| {
                let mut s = String::with_capacity(ps.len() * 22);
                for p in ps { s.push_str(&format!("{:.5},{:.5},{:.5};", p[0], p[1], p[2])); }
                crate::profile::line(format!("ok-extract: SKINREST {} {tag} n={} {s}", mesh.name, ps.len()));
            };
            dump("rest", &mesh.rest_positions);
            dump("skin", &pos);
            // Which bones drive each vertex, so the offline pass can say what OUR posing does to the segment
            // over the iris. This is a one-sided description on purpose: the rest column is the bind geometry
            // both sides share, so it says nothing about the original's posed eyelid, and a shortfall against
            // it is not by itself a defect (2026-12-12).
            let mut s = String::with_capacity(mesh.bone_idx.len() * 10);
            for (bi, w) in mesh.bone_idx.iter().zip(&mesh.weights) {
                let mut best = (0usize, 0.0f32);
                for k in 0..4 { if w[k] > best.1 { best = (bi[k] as usize, w[k]); } }
                s.push_str(&format!("{}:{:.2};", best.0, best.1));
            }
            crate::profile::line(format!("ok-extract: SKINBONE {} dominant n={} {s}", mesh.name, mesh.bone_idx.len()));
            // The UV streams, so the "every quantity of ours is mirror-symmetric between the two eyes"
            // list can be completed. `uvs` is also what the eye expression varying is built from:
            // `EyeDraw::expression_uv` (eye_gaze.rs:26) is a pure affine function of it and of
            // `main_texcoord_st`, so that stream is mirrored exactly when these are -- which is why the
            // list does not need a separate reading for it. Ranges and means only: a per-vertex compare
            // would need the two eyes' vertex orders to correspond, which nothing guarantees
            // (2026-12-12).
            let uvrange = |tag: &str, uv: &[[f32; 2]]| {
                if uv.is_empty() {
                    crate::profile::line(format!("ok-extract: SKINUV {} {tag} n=0", mesh.name));
                    return;
                }
                let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
                let (mut sx, mut sy) = (0.0f64, 0.0f64);
                for v in uv {
                    x0 = x0.min(v[0]); x1 = x1.max(v[0]);
                    y0 = y0.min(v[1]); y1 = y1.max(v[1]);
                    sx += v[0] as f64; sy += v[1] as f64;
                }
                crate::profile::line(format!(
                    "ok-extract: SKINUV {} {tag} n={} x[{x0:.6},{x1:.6}] y[{y0:.6},{y1:.6}] mean=({:.6},{:.6})",
                    mesh.name, uv.len(), sx / uv.len() as f64, sy / uv.len() as f64));
            };
            uvrange("uvs", &mesh.uvs);
            uvrange("uv2", &mesh.uv2);
            uvrange("uv3", &mesh.uv3);
            uvrange("uv4", &mesh.uv4);
            // The material's own scalars and colours for the matched parts. Printed because a per-card
            // census of one property (is `_isHighLight` on for the cards that read bright and off for
            // the others?) was otherwise a per-card code change every time: the OBJ path's manifest
            // carries card data but no material values, and `okmodel_view`'s float printer takes a
            // library id, not a card. Sorted so two cards' lines diff cleanly (2026-12-12).
            // The part's TEXTURE identity, next to its material identity. A material name does not settle which
    // asset a part came from: c06/c07's eye white carries the same `cf_m_sirome_00` as the ten cards whose
    // mesh has 107 vertices instead of 36, so the name looks identical while the asset is not. The SHA is
    // what separates "these two cards share one texture" from "they only share its name", and that is the
    // covariate check a cross-card luma claim needs before it can say which of albedo, texture and mesh
    // it is about -- a question that cost this cell three rounds of after-the-fact collinearity (2026-12-12).
    {
        use sha2::Digest;
        let sha = |b: &Option<Vec<u8>>| -> String {
            match b {
                Some(v) if !v.is_empty() => format!("{:x}", sha2::Sha256::digest(v))[..16].to_string(),
                _ => "-".to_string(),
            }
        };
        crate::profile::line(format!(
            "ok-extract: SKINTEX {} name={:?} main={} bytes={} colormask={} alphamask={}",
            mesh.name, mesh.texture_name, sha(&mesh.texture_png),
            mesh.texture_png.as_ref().map(|v| v.len()).unwrap_or(0),
            sha(&mesh.color_mask_png), sha(&mesh.alpha_mask_png)));
    }
    if let Some(mat) = mesh.mat.as_ref() {
                let mut f: Vec<_> = mat.floats.iter().collect();
                f.sort_by(|a, b| a.0.cmp(b.0));
                let mut c: Vec<_> = mat.colors.iter().collect();
                c.sort_by(|a, b| a.0.cmp(b.0));
                // `material=` and `shader=` are BOTH printed because they answer different questions, and
                // this line used to print the material under the name `shader=`. The material name is what
                // tells two assets apart under one pipeline (c12's iris is `Iris`, not `cf_m_hitomi_00`);
                // the SHADER name is what picks the UE side's material recipe
                // (`OKRuntimeSharedMaterialRecipe`, 72 of them), so a question about which recipes a card
                // actually reaches can only be answered by the shader. Printing one under the other's name
                // sends the next reader to the wrong field (2026-12-12).
                crate::profile::line(format!(
                    "ok-extract: SKINMAT {} material={} shader={} floats={:?} colors={:?}",
                    mesh.name, mat.name, mat.shader, f, c));
            }
            if std::env::var("OK_SKINREST").ok().as_deref() == Some("names") {
                crate::profile::line(format!(
                    "ok-extract: SKINBONENAMES n={} {}", skel.names.len(), skel.names.join(";")));
            }
        }
        // The normals, which no declared-input list carries: they come from the vertices, so they vary over
        // the surface, they weigh most where the light term is small, and they differ per card because the
        // face morphs differ -- the three properties this cell's main hypothesis needs. Two numbers settle
        // whether ours are the source's: the source channel's own length (a mesh ships unit normals), and
        // the length after our bind/pose transform. Skinning with a matrix that is not the inverse transpose
        // leaves lengths off 1 and directions wrong in a way that grows with the matrix's shear/scale --
        // and nothing else in our diagnostics would report it (2026-12-12).
        {
            let len = |v: &[f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            let stat = |ns: &[[f32; 3]]| {
                if ns.is_empty() { return (0usize, 0.0f32, 0.0f32, 0.0f32); }
                let (mut lo, mut hi, mut sum) = (f32::MAX, f32::MIN, 0.0f32);
                for v in ns { let l = len(v); lo = lo.min(l); hi = hi.max(l); sum += l; }
                (ns.len(), sum / ns.len() as f32, lo, hi)
            };
            let (rc, rm, rlo, rhi) = stat(&mesh.rest_normals);
            let (sc, sm, slo, shi) = stat(&mesh.normals);
            // `rest_normals` is read HERE, which is before the copy at the end of this function fills it from
            // `normals` when the lengths differ -- so an n=0 below means "not filled yet at this point", not
            // "we ship no normals". Read the source column for what we actually shade with.
            crate::profile::line(format!(
                "ok-extract: SKINNORMAL {} verts={} rest_normals_before_copy=(n={rc} len mean {rm:.5} \
                 [{rlo:.5},{rhi:.5}]) source_normals=(n={sc} len mean {sm:.5} [{slo:.5},{shi:.5}])",
                mesh.name, mesh.rest_positions.len()));
        }
        for i in 0..n {
            let m = crate::pose::mat_mul_pub(&posed[i], &binds[i]);
            let s = crate::pose::world_scale_pub(&m);
            if (s[0] - 1.0).abs() > 0.1 || (s[1] - 1.0).abs() > 0.1 || (s[2] - 1.0).abs() > 0.1 {
                eprintln!(
                    "SKINBONE {} [{}] {} prod_scale={:?}",
                    mesh.name,
                    i,
                    skel.names.get(i).map(|x| x.as_str()).unwrap_or("?"),
                    s
                );
            }
        }
    }
    // Region-limited dual-quaternion skinning: only the shoulder/arm vertices
    // use DQS, which removes the deltoid collapse without the knee bulging that
    // full DQS causes.
    if std::env::var("OK_DQSH").is_ok() {
        if let Some(dq) = crate::pose::skin_positions_dqs(mesh, &posed, &binds) {
            for i in 0..pos.len() {
                let b = mesh.bone_idx.get(i).copied().unwrap_or([0, 0, 0, 0]);
                let w = mesh.weights.get(i).copied().unwrap_or([0.0; 4]);
                let arm = (0..4).any(|k| {
                    w[k] > 0.15
                        && skel
                            .bone_ids
                            .get(b[k] as usize)
                            .and_then(|id| skel.tfs.get(id))
                            .map(|t| {
                                let n = &t.name;
                                n.contains("shoulder")
                                    || n.contains("arm")
                                    || n.contains("forearm")
                                    || n.contains("hand")
                                    || n.contains("wrist")
                            })
                            .unwrap_or(false)
                });
                if arm {
                    pos[i] = dq[i];
                }
            }
        }
    }
    // Laplacian relaxation used to be applied here but it carves a notch into
    // the pose+shape shoulder, so it is only kept behind an opt-in flag.
    if std::env::var("OK_RELAX").is_ok() {
        crate::pose::relax_positions(&mut pos, &mesh.indices, 1, 0.2);
    }
    if mesh.rest_normals.len() != mesh.normals.len() {
        mesh.rest_normals = mesh.normals.clone();
    }
    mesh.normals = mesh.rest_normals.clone();
    if let Some(nrm) = crate::pose::skin_normals(mesh, &posed, &binds) {
        mesh.normals = nrm;
    }
    if std::env::var("OK_DIAG").is_ok() && mesh.name == "o_body_a" {
        let mut band = vec![f32::MIN; 24];
        for p in &pos {
            let bx = ((p[0] + 0.24) / 0.02).floor() as i32;
            if (0..24).contains(&bx) && p[2] > -0.12 {
                let b = bx as usize;
                if p[1] > band[b] {
                    band[b] = p[1];
                }
            }
        }
        let prof: Vec<String> = band
            .iter()
            .enumerate()
            .map(|(i, y)| format!("{:.3}@{:.2}", y, -0.24 + i as f32 * 0.02))
            .collect();
        eprintln!("ok-extract: DIAG shoulder-top {}", prof.join(" "));
        let bnames: Vec<String> = skel
            .bone_ids
            .iter()
            .enumerate()
            .filter_map(|(i, id)| {
                skel.tfs.get(id).map(|t| format!("{i}:{}", t.name))
            })
            .collect();
        eprintln!("ok-extract: DIAG bones {}", bnames.join(" "));
        for (i, p) in pos.iter().enumerate() {
            if p[0].abs() > 0.20 || p[0].abs() < -0.20 {
                let mut parts = Vec::new();
                for k in 0..4 {
                    let bi = mesh.bone_idx[i][k] as usize;
                    let w = mesh.weights[i][k];
                    if w > 0.04 {
                        let nm = skel
                            .bone_ids
                            .get(bi)
                            .and_then(|id| skel.tfs.get(id))
                            .map(|t| t.name.clone())
                            .unwrap_or_else(|| "?".into());
                        parts.push(format!("{nm}:{w:.2}"));
                    }
                }
                eprintln!(
                    "ok-extract: DIAG spike v{i} ({:.3},{:.3},{:.3}) [{}]",
                    p[0],
                    p[1],
                    p[2],
                    parts.join(",")
                );
            }
        }
        for (i, p) in pos.iter().enumerate() {
            if p[1] > 0.85 && p[1] < 1.20 && p[2] > 0.05 {
                let mut parts = Vec::new();
                for k in 0..4 {
                    let bi = mesh.bone_idx[i][k] as usize;
                    let w = mesh.weights[i][k];
                    if w > 0.04 {
                        let nm = skel
                            .bone_ids
                            .get(bi)
                            .and_then(|id| skel.tfs.get(id))
                            .map(|t| t.name.clone())
                            .unwrap_or_else(|| "?".into());
                        parts.push(format!("{nm}:{w:.2}"));
                    }
                }
                eprintln!(
                    "ok-extract: DIAG breast v{i} ({:.3},{:.3},{:.3}) [{}]",
                    p[0],
                    p[1],
                    p[2],
                    parts.join(",")
                );
            }
        }
        let mut shown = 0;
        for (i, p) in pos.iter().enumerate() {
            let mut bw = 0.0f32;
            for k in 0..4 {
                let nm = skel
                    .bone_ids
                    .get(mesh.bone_idx[i][k] as usize)
                    .and_then(|id| skel.tfs.get(id))
                    .map(|t| t.name.clone())
                    .unwrap_or_default();
                if nm.contains("bust") {
                    bw = bw.max(mesh.weights[i][k]);
                }
            }
            if bw > 0.05 && shown < 25 {
                eprintln!(
                    "ok-extract: DIAG bustw v{i} ({:.3},{:.3},{:.3}) maxbust={:.2}",
                    p[0], p[1], p[2], bw
                );
                shown += 1;
            }
        }
    }
    if emit_obj || std::env::var("OK_SKINDIAG").is_ok() {
    let (mn, mx) = crate::pose::aabb(&pos);
    let mut max_bi = 0u16;
    for b in &mesh.bone_idx {
        for k in 0..4 {
            if (b[k] as usize) < 4096 {
                max_bi = max_bi.max(b[k]);
            }
        }
    }
    eprintln!(
        "ok-extract: skinned {} nv={} aabb x=[{:.3},{:.3}] y=[{:.3},{:.3}] z=[{:.3},{:.3}] bones={n} bind={} max_bi={max_bi}",
        mesh.name, mesh.positions.len(), mn[0], mx[0], mn[1], mx[1], mn[2], mx[2], mesh.bind_poses.len()
    );
    }
    if emit_obj {crate::pose::rebuild_obj(mesh, pos);}else{mesh.positions=pos;}
    true
}

/// ChaReference: HeadParent=cf_s_head, HairParent=cf_J_FaceUp_ty.
/// Head bone lives on the body; face bones live on p_cf_head_bone which is
/// SetParent(cf_s_head, worldPositionStays: false).
pub(crate) fn head_onto_body(body: Option<&crate::pose::Skeleton>, head: Option<&crate::pose::Skeleton>) -> crate::pose::Mat4 {
    let parent = body
        .and_then(|b| b.world_tf("cf_s_head"))
        .unwrap_or_else(crate::pose::ident);
    let root = head
        .map(|h| h.root_world())
        .unwrap_or_else(crate::pose::ident);
    crate::pose::under_parent(&parent, &root)
}

pub(crate) fn is_head_attach(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.starts_with("cf_j_")
        || n.starts_with("a_n_hair")
        || n.starts_with("a_n_head")
        || n.starts_with("a_n_megane")
        || n.starts_with("a_n_ear")
        || n.starts_with("a_n_nose")
        || n.starts_with("a_n_mouth")
}

pub(crate) fn bone_world(
    body: Option<&crate::pose::Skeleton>,
    head: Option<&crate::pose::Skeleton>,
    name: &str,
) -> Option<crate::pose::Mat4> {
    if name.is_empty() || name.eq_ignore_ascii_case("none") || name == "0" {
        return None;
    }
    // ChaReference: HairParent / a_n_hair_* / a_n_head* live on the head prefab
    // (CreateReferenceInfo case 1). oo_base also contains p_cf_head_bone, so
    // looking up those names on the body skeleton would hit the unparented copy.
    if is_head_attach(name) {
        if let Some(h) = head {
            if let Some(m) = h.world_tf(name) {
                let attach = head_onto_body(body, head);
                return Some(crate::pose::mat_mul_pub(&attach, &m));
            }
        }
    }
    if let Some(b) = body {
        if let Some(m) = b.world_tf(name) {
            return Some(m);
        }
    }
    if let Some(h) = head {
        if let Some(m) = h.world_tf(name) {
            let attach = head_onto_body(body, head);
            return Some(crate::pose::mat_mul_pub(&attach, &m));
        }
    }
    None
}

/// Preserve the actual Transform ancestry for DynamicBone. A composed socket
/// matrix can contain shear and cannot be reduced to one local TRS.
pub(crate) fn attachment_transform_chain(body:Option<&crate::pose::Skeleton>,head:Option<&crate::pose::Skeleton>,name:&str,local:&crate::pose::Mat4)->Option<Vec<crate::pose::Tf>> {
    use crate::pose::{Tf,ident,mat_mul_pub,trs};
    let path=|skel:&crate::pose::Skeleton,key:&str|->Option<Vec<Tf>> {
        let mut id=skel.names.iter().position(|n|n.eq_ignore_ascii_case(key)).and_then(|i|skel.bone_ids.get(i).copied())
            .or_else(||skel.tfs.iter().filter(|(_,tf)|tf.name.eq_ignore_ascii_case(key)).map(|(id,_)|*id).min())?;
        let mut chain=Vec::new();let mut seen=std::collections::HashSet::new();
        loop {if !seen.insert(id){return None;}let tf=skel.tfs.get(&id)?;chain.push(tf.clone());
            match tf.parent.filter(|p|*p!=0) {Some(parent)=>id=parent,None=>break,}}
        chain.reverse();Some(chain)
    };
    let use_head=head.is_some_and(|h|h.world_tf(name).is_some())
        && (is_head_attach(name)||body.is_none_or(|b|b.world_tf(name).is_none()));
    let mut chain=if use_head {
        let mut prefix=body.and_then(|b|path(b,"cf_s_head")).unwrap_or_default();
        let mut suffix=path(head?,name)?;
        // Head SetParent(cf_s_head,false) replaces the authored root world.
        let root=suffix.first_mut()?;root.pos=[0.;3];root.rot=[0.,0.,0.,1.];root.scale=[1.;3];
        prefix.extend(suffix);prefix
    } else {path(body?,name)?};
    let mut extra=Tf {name:"__ok_attachment_local".into(),parent:None,sibling_index:None,pos:[0.;3],rot:[0.,0.,0.,1.],scale:[1.;3]};
    crate::pose::replace_local_trs(&mut extra,local);chain.push(extra);
    let represented=chain.iter().fold(ident(),|m,tf|mat_mul_pub(&m,&trs(tf.pos,tf.rot,tf.scale)));
    let expected=mat_mul_pub(&bone_world(body,head,name)?,local);
    if represented.iter().flatten().zip(expected.iter().flatten()).any(|(a,b)|!a.is_finite()||(a-b).abs()>2e-5){return None;}
    Some(chain)
}

/// **挂到另一个饰品的骨上时的那条链** —— 刻意是**另一个入口**，
/// `attachment_transform_chain` 一个字都没动。
///
/// 这样「没有 `okAp` 的卡，输出逐位元不变」就是**由构造保证的**：
/// 既有的呼叫端全部还呼叫既有那支，而它的函式体没有新分支。
/// （协调者点名的那道门：这一刀的风险不在新功能，在那 99% 不用这个功能的卡。）
///
/// `parent_world` 是挂点所属饰品自己挂的那根**身体骨**的世界变换 —— 由既有那条
/// 已对齐原作的路算（`bone_world`／`attachment_transform_chain`），**这里不重算**。
pub(crate) fn accessory_attachment_chain(
    parent_world: &crate::pose::Mat4,
    x_local: &crate::pose::Mat4,
    rig: &crate::pose::Skeleton,
    bone: &str,
    local: &crate::pose::Mat4,
) -> Option<Vec<crate::pose::Tf>> {
    let world = crate::acc_parent_ext::attach_point_on_accessory(parent_world, x_local, rig, bone)?;
    ext_accessory_chain(&world, local)
}

/// **已经算好的挂点世界变换 ＋ 这个饰品自己的本地摆放 → 那条链。**
///
/// 和既有那条链（`attachment_transform_chain`）同一个形状：一串 `Tf`，fold 起来等於 `world * local`。
/// 而那支**一个字都没动** —— 没有 `okAp` 的卡走的还是它（`acc_parent_ext` 那道快路径门钉着）。
pub(crate) fn ext_accessory_chain(world:&crate::pose::Mat4, local:&crate::pose::Mat4)
    -> Option<Vec<crate::pose::Tf>>
{
    let mut at = crate::pose::Tf { name: "__ok_acc_attach".into(), parent: None, sibling_index: None,
        pos: [0.; 3], rot: [0., 0., 0., 1.], scale: [1.; 3] };
    crate::pose::replace_local_trs(&mut at, &world);
    let mut extra = crate::pose::Tf { name: "__ok_attachment_local".into(), parent: None, sibling_index: None,
        pos: [0.; 3], rot: [0., 0., 0., 1.], scale: [1.; 3] };
    crate::pose::replace_local_trs(&mut extra, local);
    Some(vec![at, extra])
}

pub(crate) fn accessory_slot_from_property(property: &str) -> Option<usize> {
    let p = property.to_ascii_lowercase();
    let i = p.find("accessory")?;
    let rest = &p[i + 9..];
    let n: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if n.is_empty() {
        None
    } else {
        n.parse().ok()
    }
}

pub(crate) fn acc_move_matrix(mv: crate::card::AccMove) -> crate::pose::Mat4 {
    let pos = [mv.pos[0] * 0.01, mv.pos[1] * 0.01, mv.pos[2] * 0.01];
    let scl = [
        mv.scale[0].clamp(0.01, 100.0),
        mv.scale[1].clamp(0.01, 100.0),
        mv.scale[2].clamp(0.01, 100.0),
    ];
    crate::pose::local_trs(pos, mv.rot, scl)
}

pub(crate) fn identity_move() -> crate::pose::Mat4 {
    crate::pose::local_trs([0.0; 3], [0.0; 3], [1.0, 1.0, 1.0])
}

/// `UpdateAccessoryMoveFromInfo`: HideHair==1 resets both N_move locals to identity.
pub(crate) fn acc_place_moves(a: &crate::card::AccPart, hide_hair: bool) -> [crate::pose::Mat4; 2] {
    if hide_hair {
        let id = identity_move();
        return [id, id];
    }
    [acc_move_matrix(a.add_move[0]), acc_move_matrix(a.add_move[1])]
}

pub(crate) fn hide_hair_list(entry: &ListEntry) -> bool {
    entry.info("HideHair") == "1"
}

thread_local! {
    pub(crate) static ACC_PLACE: std::cell::RefCell<Option<[crate::pose::Mat4; 2]>> =
        const { std::cell::RefCell::new(None) };
}

pub(crate) struct AccPlaceGuard;

impl Drop for AccPlaceGuard {
    fn drop(&mut self) {
        ACC_PLACE.with(|c| *c.borrow_mut() = None);
    }
}

pub(crate) fn begin_acc_place(moves: [crate::pose::Mat4; 2]) -> AccPlaceGuard {
    ACC_PLACE.with(|c| *c.borrow_mut() = Some(moves));
    AccPlaceGuard
}

pub(crate) fn acc_local_for(card: &CardInfo, property: &str) -> Option<crate::pose::Mat4> {
    let slot = accessory_slot_from_property(property)?;
    let a = card.accessory.get(slot)?;
    let m = acc_move_matrix(a.add_move[0]);
    if std::env::var("OK_DIAG").is_ok() {
        eprintln!(
            "ok-extract: acc_local slot={slot} j0={:?} j1={:?}",
            a.add_move[0], a.add_move[1]
        );
    }
    Some(m)
}

pub(crate) fn resolve_acc_parent(card_key: &str, catalog_parent: &str) -> String {
    // ChaControl.ChangeAccessoryNoAsync (ChaControl.cs:10352):
    //   if (parentKey == "") parentKey = list.Parent;
    //   ChangeAccessoryParent(slot, parentKey);
    if std::env::var("OK_ACCPAR").is_ok() {
        eprintln!("ok-extract: ACCPAR card={card_key:?} list={catalog_parent:?}");
    }
    // The card stores the generic `a_n_head` for accessories whose list Parent is
    // the specific `a_n_headtop` (HEXA Hachikuji Headband). `OK_ACCLISTPARENT`
    // prefers the list value; the default uses the card (what ChaControl.cs:10352
    // does, and what the game's mesh dump shows).
    if std::env::var("OK_ACCLISTPARENT").is_ok()
        && card_key == "a_n_head"
        && catalog_parent == "a_n_headtop"
    {
        return catalog_parent.to_string();
    }
    if card_key.is_empty() {
        catalog_parent.to_string()
    } else {
        card_key.to_string()
    }
}

pub(crate) fn parent_for_part(
    card: &CardInfo,
    property: &str,
    entry_parent: &str,
    role: &str,
) -> Option<String> {
    if role.contains("hair") {
        return Some("cf_J_FaceUp_ty".into());
    }
    if role.contains("acc") {
        if let Some(slot) = accessory_slot_from_property(property) {
            if let Some(a) = card.accessory.get(slot) {
                if !a.parent_key.is_empty() {
                    return Some(resolve_acc_parent(&a.parent_key, entry_parent));
                }
            }
        }
        if !entry_parent.is_empty() && entry_parent != "0" && entry_parent != "null" {
            return Some(entry_parent.to_string());
        }
    }
    None
}

pub(crate) fn apply_parent(mesh: &mut ExtractedMesh, m: &crate::pose::Mat4) {
    apply_parent_geometry(mesh, m);
    crate::pose::rebuild_obj(mesh, mesh.positions.clone());
}

/// Live playback consumes positions/normals; OBJ text belongs to export only.
pub(crate) fn apply_parent_geometry(mesh: &mut ExtractedMesh, m: &crate::pose::Mat4) {
    crate::pose::apply_mat(&mut mesh.positions, m);
    for n in &mut mesh.normals {
        *n = crate::pose::rot_normal(m, *n);
    }
}

#[cfg(test)]
mod microscopic_skinned_prefab_tests {
    use super::*;

    /// A mod that authors a skinned mesh at 1e-5 and puts the scale-up on the mesh GameObject
    /// ([yeeted] HK416's `SMD/head`): the bind poses carry nothing, so without the prefab transform the
    /// part stays microscopic, its bounds round to a point and the renderer culls it at every distance.
    fn microscopic_head(scale: f32) -> ExtractedMesh {
        let mut prefab = crate::pose::ident();
        for i in 0..3 {
            prefab[i][i] = scale;
        }
        ExtractedMesh {
            name: "SMD/head".into(),
            // 1e-5 across, the size the mod authors it at.
            positions: vec![[0., 0., 0.], [1.2e-5, 0., 0.], [0., 9e-6, 0.], [0., 0., 1.4e-5]],
            normals: vec![[0., 1., 0.]; 4],
            indices: vec![0, 1, 2],
            uvs: vec![[0., 0.]; 4],
            // Skinned, and its bind poses do not carry the prefab transform.
            renderer_skinned: Some(true),
            prefab_local: Some(prefab),
            ..Default::default()
        }
    }

    fn span(mesh: &ExtractedMesh) -> f32 {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for v in &mesh.positions {
            for i in 0..3 {
                lo[i] = lo[i].min(v[i]);
                hi[i] = hi[i].max(v[i]);
            }
        }
        (0..3).map(|i| hi[i] - lo[i]).fold(0., f32::max)
    }

    #[test]
    fn a_skinned_part_too_small_to_wear_gets_its_prefab_transform() {
        let mut mesh = microscopic_head(21392.);
        snap_under_parent(&mut mesh, &crate::pose::ident(), None, None);
        let across = span(&mesh);
        assert!(
            (TOO_SMALL_TO_WEAR..=TOO_BIG_TO_WEAR).contains(&across),
            "the part should come out a size a character can wear, got {across}"
        );
    }

    /// The walk's new column: a part too small to see is counted, one of a normal size is not, and an invisible
    /// one is not (it is not what the user is missing).
    #[test]
    fn the_tiny_part_column_counts_only_visible_parts_nobody_can_see() {
        let tri = |span: f32| vec![[0., 0., 0.], [span, 0., 0.], [0., span, 0.]];
        // HK416's hair before the fix: visible, counted everywhere, and culled at every distance.
        assert!(too_small_to_see(true, &tri(0.000023)));
        // A part of a normal size, and the same tiny part when the card does not show it at all.
        assert!(!too_small_to_see(true, &tri(0.3)));
        assert!(!too_small_to_see(false, &tri(0.000023)));
        // A part with no geometry is a different complaint; this column is for parts that have some.
        assert!(!too_small_to_see(true, &[]));
        // And the column must not fire on the size the scale fix already rescues, or the two mask each other.
        assert!(!too_small_to_see(true, &tri(TOO_SMALL_TO_WEAR)));
    }

    /// The other side of the same rule: the usual skinned part, whose bind poses already carry the
    /// prefab transform, must not have it applied a second time. Here the mesh arrives at a normal
    /// size, so the transform (whatever it says) is left alone.
    #[test]
    fn a_skinned_part_of_a_normal_size_is_left_alone() {
        let mut mesh = microscopic_head(21392.);
        mesh.positions = vec![[0., 0., 0.], [0.12, 0., 0.], [0., 0.09, 0.], [0., 0., 0.14]];
        let before = span(&mesh);
        snap_under_parent(&mut mesh, &crate::pose::ident(), None, None);
        let after = span(&mesh);
        assert!(
            (after - before).abs() < 1e-6,
            "a part already the right size must not be scaled again: {before} -> {after}"
        );
    }

    /// And a part that the transform would not rescue is left alone too, so the rule cannot turn a
    /// genuinely empty or broken part into a giant one.
    #[test]
    fn a_transform_that_would_not_bring_it_into_range_is_not_applied() {
        let mut mesh = microscopic_head(1e9);
        snap_under_parent(&mut mesh, &crate::pose::ident(), None, None);
        let across = span(&mesh);
        assert!(across < TOO_SMALL_TO_WEAR, "nothing should have been applied, got {across}");
    }
}

#[cfg(test)]
mod live_skin_geometry_tests {
    #[test]
    fn live_geometry_matches_export_without_generating_obj() {
        use super::*;
        let mut rotated=crate::pose::ident();
        rotated[0][0]=0.;rotated[0][1]=-1.;rotated[1][0]=1.;rotated[1][1]=0.;
        rotated[0][3]=2.;rotated[2][3]=-0.3;
        let skeleton=crate::pose::Skeleton {names:vec!["a".into(),"b".into()],
            worlds:vec![crate::pose::ident(),rotated],rest:vec![crate::pose::ident();2],
            smr_count:2,tfs:Default::default(),bone_ids:vec![1,2],source_mesh:0};
        let source=ExtractedMesh {name:"live_geometry_fixture".into(),
            positions:vec![[0.2,0.4,0.7],[1.,-0.5,0.3],[0.;3]],
            rest_positions:vec![[0.2,0.4,0.7],[1.,-0.5,0.3],[0.;3]],
            normals:vec![[0.,1.,0.];3],rest_normals:vec![[0.,1.,0.];3],
            weights:vec![[0.75,0.25,0.,0.],[0.,1.,0.,0.],[0.;4]],
            bone_idx:vec![[0,1,0,0];3],bind_poses:vec![crate::pose::ident();2],
            indices:vec![0,1,2],uvs:vec![[0.,0.];3],..Default::default()};
        let mut exported=source.clone();let mut live=source;
        assert!(skin_mesh(&mut exported,&skeleton));assert!(skin_mesh_geometry(&mut live,&skeleton));
        assert_eq!(live.positions,exported.positions);assert_eq!(live.normals,exported.normals);
        assert!(live.obj.is_empty());assert!(exported.obj.is_empty(),"the OBJ text is made when written");
        apply_parent(&mut exported,&rotated);apply_parent_geometry(&mut live,&rotated);
        assert_eq!(live.positions,exported.positions);assert_eq!(live.normals,exported.normals);
        assert!(live.obj.is_empty());
    }
}

/// Nothing a character wears is this small across, and nothing is this big: the window a part has to be
/// outside of before `snap_under_parent` will add a skinned renderer's prefab transform. In the units the
/// positions reach this function in, a KKS character is on the order of 1 and her smallest accessory
/// (an ear stud) is around 0.005, so 0.0005 is two orders below the smallest real part and seven orders
/// above the 1e-7..1e-5 a microscopically authored mesh lands at.
const TOO_SMALL_TO_WEAR: f32 = 0.0005;
const TOO_BIG_TO_WEAR: f32 = 100.;

/// **The parts a whole-collection walk cannot otherwise see** (the coordinator, 2026-12-17): visible parts whose
/// final world box is under a tenth of a millimetre across. Such a part is counted, listed and reported as drawn,
/// and the renderer culls it at every distance, so every count a walk takes says the card is fine while the user
/// sees a bald head (`[Yeeted] HK416`, `UMP9`, `Sharon` in `Full-20261217c`). Nothing worn is this small, so any
/// count above zero is a card to look at by eye.
///
/// `0.0001` is in the units the session's positions are in, where a character stands about 1.6 tall: a tenth of a
/// millimetre. That is five times under `TOO_SMALL_TO_WEAR`, the size at which `snap_under_parent` will step in,
/// so a part this rule reports is one that no scale fix claimed -- the two do not mask each other.
pub fn tiny_visible_parts(parts: &[crate::session::SessionPart]) -> usize {
    parts.iter().filter(|p| too_small_to_see(p.render_visible, &p.positions)).count()
}

/// The rule itself, apart from the session type so it can be tested: a part the user is meant to see, that has
/// geometry, and whose box is under a tenth of a millimetre.
pub(crate) fn too_small_to_see(visible: bool, positions: &[[f32; 3]]) -> bool {
    visible && !positions.is_empty() && part_span(positions) < TOO_SMALL_TO_SEE
}

const TOO_SMALL_TO_SEE: f32 = 0.0001;

/// The largest side of a point set's axis-aligned box.
fn part_span(positions: &[[f32; 3]]) -> f32 {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for v in positions {
        for i in 0..3 {
            lo[i] = lo[i].min(v[i]);
            hi[i] = hi[i].max(v[i]);
        }
    }
    (0..3).map(|i| hi[i] - lo[i]).fold(0., f32::max)
}

/// A skinned renderer is normally the other way round from a rigid one: its bind poses already carry the
/// mesh GameObject's prefab transform, and applying it again would multiply it in twice -- which is why
/// both placement paths skip it for a skinned mesh. Some mods author the mesh microscopically and put the
/// scale-up on the GameObject instead ([yeeted] HK416's `SMD/head`: 1e-5 across, `prefab_local
/// scl=[21392, …]`), and then the bind poses carry nothing. The part comes out 1e-5 across, its bounds
/// round to a point, and the renderer culls it at every distance: the card opened with her hair present in
/// every count we take and nothing of it on screen (2026-12-17, ERROR_LOG). Measured, not assumed, and
/// only in the one direction that can be checked: the transform goes on when the part is smaller than
/// anything a character can wear **and** it brings the part back to a size one can.
pub(crate) fn prefab_for_microscopic_skinned(
    mesh: &ExtractedMesh,
    m: &crate::pose::Mat4,
) -> Option<crate::pose::Mat4> {
    if !mesh.uses_skin_renderer() || mesh.positions.is_empty() {
        return None;
    }
    let p = mesh.prefab_local.as_ref()?;
    let span = |mat: &crate::pose::Mat4| -> f32 {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for v in &mesh.positions {
            let w = crate::pose::mat_vec(mat, *v);
            for i in 0..3 {
                lo[i] = lo[i].min(w[i]);
                hi[i] = hi[i].max(w[i]);
            }
        }
        (0..3).map(|i| hi[i] - lo[i]).fold(0., f32::max)
    };
    let without = span(m);
    let with = span(&crate::pose::mat_mul_pub(m, p));
    if without > 0. && without < TOO_SMALL_TO_WEAR && (TOO_SMALL_TO_WEAR..=TOO_BIG_TO_WEAR).contains(&with) {
        eprintln!(
            "ok-extract: skinned part {} is {without:.6} across, which nothing worn can be; its \
             GameObject's prefab transform (its bind poses carry none) brings it to {with:.3}",
            mesh.name
        );
        return Some(crate::pose::mat_mul_pub(m, p));
    }
    None
}

/// `SetParent(parent, worldPositionStays: false)` then optional accessory
/// local TRS: world = parent * local * inv(prefab_root) * skinned_prefab.
pub(crate) fn snap_under_parent(
    mesh: &mut ExtractedMesh,
    parent_world: &crate::pose::Mat4,
    part_skel: Option<&crate::pose::Skeleton>,
    part_local: Option<&crate::pose::Mat4>,
) {
    // ChaControl.UpdateAccessoryMoveFromInfo replaces the prefab `N_move` node's
    // local TRS with the card's addMove, so
    //   meshWorld = parentWorld * N_moveParentWorld * addMove * inv(N_moveWorld)
    // (see `ChaControl.cs:2570` + `ChangeAccessoryParent`). `move_nodes` holds
    // (N_moveParentWorld, N_moveWorld) in prefab space. Without this term the
    // authored N_move transform is left in place, so accessories whose prefab
    // ships a non-identity N_move (scale/rotation) render offset/mirrored.
    let move_node = mesh.move_nodes.first().copied().flatten();
    let mut m = *parent_world;
    if let Some(l) = part_local {
        if let Some((n_parent, n_self)) = move_node {
            m = crate::pose::mat_mul_pub(&m, &n_parent);
            m = crate::pose::mat_mul_pub(&m, l);
            m = crate::pose::mat_mul_pub(&m, &crate::pose::mat_inv_pub(&n_self));
        }
    }
    // Non-skinned accessories (MeshFilter) do not get the mesh GameObject's
    // prefab transform from bind poses, so apply it here or they land at the
    // parent origin (an accessory hair arc becomes a halo above the head).
    if !mesh.uses_skin_renderer() {
        if let Some(p) = mesh.prefab_local.as_ref() {
            m = crate::pose::mat_mul_pub(&m, p);
        }
    } else if let Some(fixed) = prefab_for_microscopic_skinned(mesh, &m) {
        m = fixed;
    }
    if std::env::var("OK_SNAPDIAG").is_ok() && !mesh.positions.is_empty() {
        eprintln!(
            "ok-extract: SNAPDIAG {} before p0={:?} parent={:?} local={:?} m={:?} move0={:?} move1={:?} prefab_local={:?}",
            mesh.name,
            mesh.positions[0],
            crate::pose::mat_pos(parent_world),
            part_local.map(|l| crate::pose::mat_pos(l)),
            crate::pose::mat_pos(&m),
            move_node.map(|(p, s)| (crate::pose::mat_pos(&p), crate::pose::mat_pos(&s))),
            mesh.move_nodes.get(1).copied().flatten().map(|(p, s)| (crate::pose::mat_pos(&p), crate::pose::mat_pos(&s))),
            mesh.prefab_local.as_ref().map(crate::pose::mat_pos)
        );
    }
    if let Some(ps) = part_skel.filter(|_|mesh.uses_skin_renderer()) {
        // With `move_nodes` the N_move inverse already removes the prefab
        // transform; otherwise subtract the skeleton root so we don't double the
        // prefab root transform.
        if move_node.is_none() {
            let root = ps.root_world();
            eprintln!(
                "ok-extract: snap {} root pos={:?} scl={:?}",
                mesh.name,
                crate::pose::mat_pos(&root),
                crate::pose::world_scale_pub(&root)
            );
            m = crate::pose::mat_mul_pub(&m, &crate::pose::mat_inv_pub(&root));
        }
    }
    apply_parent(mesh, &m);
    if std::env::var("OK_SNAPDIAG").is_ok() && !mesh.positions.is_empty() {
        eprintln!(
            "ok-extract: SNAPDIAG {} after p0={:?} m={:?}",
            mesh.name,
            mesh.positions[0],
            crate::pose::mat_pos(&m)
        );
    }
}

/// Body-space bake of `ChangeAccessoryParent` + `UpdateAccessoryMoveFromInfo`.
/// Both `N_move` and `N_move2` locals are replaced, then the mesh is left in
/// body space with `parent_bone` cleared (the viewer must not attach again).
pub(crate) fn snap_accessory(
    mesh: &mut ExtractedMesh,
    parent_world: &crate::pose::Mat4,
    part_skel: Option<&crate::pose::Skeleton>,
    locals: &[crate::pose::Mat4; 2],
) {
    let m = accessory_placement_matrix(mesh, parent_world, part_skel, locals);
    if crate::pose::accdiag_matches(&mesh.name) {
        eprintln!("ok-extract: ACCDIAG snap mesh={} attach_matrix={:?} locals={:?} move_nodes={:?} renderer_prefab={:?}",
            mesh.name, m, locals, mesh.move_nodes, mesh.prefab_local);
    }
    apply_parent(mesh, &m);
    mesh.parent_bone = None;
}

pub(crate) fn accessory_placement_matrix(
    mesh: &ExtractedMesh,
    parent_world: &crate::pose::Mat4,
    part_skel: Option<&crate::pose::Skeleton>,
    locals: &[crate::pose::Mat4; 2],
) -> crate::pose::Mat4 {
    let mut chain = crate::pose::ident();
    let mut any = false;
    for j in 0..2 {
        let Some((n_parent, n_self)) = mesh.move_nodes[j] else {
            continue;
        };
        let mut step = n_parent;
        step = crate::pose::mat_mul_pub(&step, &locals[j]);
        step = crate::pose::mat_mul_pub(&step, &crate::pose::mat_inv_pub(&n_self));
        chain = crate::pose::mat_mul_pub(&chain, &step);
        any = true;
    }
    let mut m = if any {
        crate::pose::mat_mul_pub(parent_world, &chain)
    } else {
        // UpdateAccessoryMoveFromInfo writes only existing objAcsMove[j]
        // objects. A prefab without N_move has no card move to apply.
        *parent_world
    };
    // A bundle may contain a Transform hierarchy even for a MeshFilter.
    // Such a rigid renderer has no skin palette to apply its prefab matrix.
    if !mesh.uses_skin_renderer() {
        if let Some(p) = mesh.prefab_local.as_ref() {
            m = crate::pose::mat_mul_pub(&m, p);
        }
    }
    if mesh.uses_skin_renderer() && part_skel.is_some() && !any {
        if let Some(ps) = part_skel {
            m = crate::pose::mat_mul_pub(&m, &crate::pose::mat_inv_pub(&ps.root_world()));
        }
    }
    // The skinned vertex is already in the head bone's world space. Applying
    // the renderer's transform scale here shrinks it a second time. BakeMesh
    // followed by TransformPoint is a diagnostic export, not the GPU skin path.
    // Unless the part is microscopic and only this transform can explain it: an
    // accessory with a card move comes through here, not `snap_under_parent`,
    // so the rule has to be on both paths (HK416's hair is placed here).
    if let Some(fixed) = prefab_for_microscopic_skinned(mesh, &m) {
        m = fixed;
    }
    m
}

/// UpdateAccessoryMoveFromInfo writes each Transform independently. A second
/// move node may affect only some SMR bones; one post-skin matrix cannot express
/// that hierarchy (the neck ring and hanging tie share one renderer).
pub(crate) fn accessory_skeleton_with_moves(mesh: &ExtractedMesh,
    part_skel: Option<&crate::pose::Skeleton>, locals: &[crate::pose::Mat4; 2])
    -> Option<crate::pose::Skeleton>
{
    if !mesh.uses_skin_renderer() || !mesh.move_nodes.iter().any(Option::is_some) { return None; }
    let mut skel = mesh.smr_skel.clone().or_else(|| part_skel.cloned())?;
    let mut replacements = Vec::new();
    for j in 0..2 {
        let Some((_, authored_world)) = mesh.move_nodes[j] else { continue; };
        let name = if j == 0 { "N_move" } else { "N_move2" };
        let id = skel.tfs.iter().filter(|(_, tf)|
            tf.name.eq_ignore_ascii_case("N_move") || tf.name.eq_ignore_ascii_case("N_move2"))
            .filter(|(id, _)| {
                let world = crate::pose::world_of_id(**id, &skel.tfs);
                world.iter().flatten().zip(authored_world.iter().flatten())
                    .all(|(a,b)| (a-b).abs() < 1e-5)
            }).min_by_key(|(id,tf)| {
                // Split accessory prefabs can alias their original N_move2 as
                // the instantiated item's first move node. Coincident authored
                // matrices do not establish identity: prefer an actual SMR bone
                // ancestor, then the conventional name for ordinary prefabs.
                let referenced = skel.bone_ids.iter().any(|bone| {
                    let mut current = Some(*bone);
                    for _ in 0..skel.tfs.len() {
                        let Some(node) = current else { break; };
                        if node == **id { return true; }
                        current = skel.tfs.get(&node).and_then(|tf| tf.parent);
                    }
                    false
                });
                (!referenced, !tf.name.eq_ignore_ascii_case(name), **id)
            }).map(|(id,_)| *id)?;
        replacements.push((id,j));
    }
    for (id,j) in replacements { crate::pose::replace_local_trs(skel.tfs.get_mut(&id)?, &locals[j]); }
    skel.rebuild_worlds();
    Some(skel)
}

#[cfg(test)]
#[test]
pub(crate) fn accessory_moves_preserve_independent_skin_branches() {
    use crate::pose::{Skeleton,Tf,ident,world_of_id,local_trs};
    let tf = |name: &str, parent| Tf {name:name.into(),parent,sibling_index:None,
        pos:[0.;3],rot:[0.,0.,0.,1.],scale:[1.;3]};
    for nested in [false,true] {
        let mut tfs=std::collections::HashMap::from([
            (1,tf("root",None)),(2,tf("N_move",Some(1))),
            (3,tf("N_move2",Some(if nested {2}else{1}))),
            (4,tf("fixed",Some(2))),(5,tf("hanging",Some(3)))]);
        tfs.get_mut(&3).unwrap().pos=[0.,7.,0.];
        let mut skel=Skeleton {names:vec!["fixed".into(),"hanging".into()],worlds:vec![],
            rest:vec![ident();2],smr_count:2,tfs: tfs.into(),bone_ids:vec![4,5],source_mesh:0};
        skel.rebuild_worlds();
        let mut mesh=ExtractedMesh {renderer_skinned:Some(true),smr_skel:Some(skel.clone()),
            positions:vec![[1.,0.,0.];3],normals:vec![[0.,1.,0.];3],
            weights:vec![[1.,0.,0.,0.],[1.,0.,0.,0.],[0.5,0.5,0.,0.]],
            bone_idx:vec![[0,0,0,0],[1,0,0,0],[0,1,0,0]],bind_poses:vec![ident();2],
            move_nodes:[Some((ident(),world_of_id(2,&skel.tfs))),
                Some((world_of_id(if nested{2}else{1},&skel.tfs),world_of_id(3,&skel.tfs)))],
            ..Default::default()};
        let locals=[local_trs([10.,0.,0.],[0.;3],[2.,1.,1.]),
            local_trs([0.,3.,0.],[0.,0.,90.],[1.;3])];
        let moved=accessory_skeleton_with_moves(&mesh,None,&locals).unwrap();
        assert!(skin_mesh(&mut mesh,&moved));
        let expected=if nested {[[12.,0.,0.],[10.,4.,0.],[11.,2.,0.]]}
            else {[[12.,0.,0.],[0.,4.,0.],[6.,2.,0.]]};
        for (a,b) in mesh.positions.iter().zip(expected) {for i in 0..3 {assert!((a[i]-b[i]).abs()<2e-6);}}
        assert_eq!(moved.rest,skel.rest,"card placement must not rewrite mesh bind/rest data");
    }
}

#[cfg(test)]
#[test]
pub(crate) fn accessory_split_move_alias_uses_actual_skin_ancestor() {
    use crate::pose::{Skeleton,Tf,ident,local_trs};
    let tf = |name:&str,parent| Tf {name:name.into(),parent,sibling_index:None,
        pos:[0.;3],rot:[0.,0.,0.,1.],scale:[1.;3]};
    let tfs=std::collections::HashMap::from([(1,tf("root",None)),
        (2,tf("N_move",Some(1))),(3,tf("N_move2",Some(1))),(4,tf("right",Some(3)))]);
    let mut skel=Skeleton {names:vec!["right".into()],worlds:vec![],rest:vec![ident()],
        smr_count:1,tfs: tfs.into(),bone_ids:vec![4],source_mesh:0};skel.rebuild_worlds();
    let mesh=ExtractedMesh {renderer_skinned:Some(true),smr_skel:Some(skel),
        move_nodes:[Some((ident(),ident())),None],..Default::default()};
    let moved=accessory_skeleton_with_moves(&mesh,None,&[local_trs([3.,2.,1.],[0.;3],[1.;3]),ident()]).unwrap();
    assert_eq!(crate::pose::mat_pos(&moved.worlds[0]),[3.,2.,1.]);
    assert_eq!(moved.tfs[&2].pos,[0.;3],"an unrelated coincident node must remain authored");
}

#[test]
pub(crate) fn attachment_chain_preserves_body_shear_and_prefers_live_head() {
    use crate::pose::{Skeleton,Tf,ident,trs,mat_mul_pub};
    let tf=|name:&str,parent,pos,rot,scale|Tf{name:name.into(),parent,sibling_index:None,pos,rot,scale};
    let angle=std::f32::consts::FRAC_PI_8;
    let mut body=Skeleton{names:vec!["a_n_neck".into(),"cf_s_head".into()],worlds:vec![],rest:vec![ident();2],smr_count:2,bone_ids:vec![2,3],source_mesh:0,
        tfs:std::collections::HashMap::from([(1,tf("root",None,[0.;3],[0.,0.,0.,1.],[2.,1.,1.])),(2,tf("a_n_neck",Some(1),[0.,1.,0.],[0.,0.,angle.sin(),angle.cos()],[1.;3])),(3,tf("cf_s_head",Some(2),[0.,2.,0.],[0.,0.,0.,1.],[0.8,1.,1.2])),(4,tf("a_n_headside",Some(1),[99.;3],[0.,0.,0.,1.],[1.;3]))]).into()};body.rebuild_worlds();
    let mut head=Skeleton{names:vec!["p_cf_head_bone".into(),"a_n_headside".into()],worlds:vec![],rest:vec![ident();2],smr_count:2,bone_ids:vec![100,101],source_mesh:0,
        tfs:std::collections::HashMap::from([(100,tf("p_cf_head_bone",None,[0.,10.,0.],[0.,0.,0.,1.],[1.;3])),(101,tf("a_n_headside",Some(100),[0.,0.5,0.],[0.,0.,angle.sin(),angle.cos()],[1.;3]))]).into()};head.rebuild_worlds();
    for name in ["a_n_neck","a_n_headside"] {
        let chain=attachment_transform_chain(Some(&body),Some(&head),name,&ident()).unwrap();
        let actual=chain.iter().fold(ident(),|m,tf|mat_mul_pub(&m,&trs(tf.pos,tf.rot,tf.scale)));
        let expected=bone_world(Some(&body),Some(&head),name).unwrap();
        assert!(actual.iter().flatten().zip(expected.iter().flatten()).all(|(a,b)|(a-b).abs()<1e-6));
        assert!(actual[0][3].abs()<99.,"unparented body copy of head socket must not win");
    }
}

#[cfg(test)]
mod parent_tests {
    /// **Does a body joint (`cf_j_*`) resolve as an accessory attach point at all?** (痛点 §8a(i):
    /// "一个 `cf_j_*` 的名字在结构上有机会直接解析得到 -- **未量**，一张卡就能试出来".)
    ///
    /// `KK_MoreAccessoryParents` adds body joints to the original's fixed `a_n_*` list; our list
    /// (`data/editor_accessory_parents.json`) has only the 54 `a_n_*`. But our resolution is by name against
    /// the body and head skeletons (`attachment_transform_chain`), not against that list -- so the question is
    /// whether the names are in the skeleton, and this prints the answer instead of guessing it.
    #[test]
    #[ignore = "diagnostic: which cf_j_* joints resolve as attach points (prints a table)"]
    fn diag_body_joints_resolve_as_attach_points() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/CharacterCards/CrowdAPNG/C001.png");
        let session = crate::oklib::open_test_card(&path, 0).unwrap();
        let body = crate::skel_export::bind_body(&session).expect("body skeleton");
        let head = session.head_rest.clone();
        let joints: Vec<&String> = body.names.iter().filter(|n| n.starts_with("cf_j_")).collect();
        eprintln!("JOINTS body_bones={} cf_j={} a_n={}", body.names.len(), joints.len(),
            body.names.iter().filter(|n| n.starts_with("a_n_")).count());
        // The ones KK_MoreAccessoryParents names first: the fingers, plus a few trunk joints to compare against.
        let wanted = ["cf_j_index01_L", "cf_j_thumb01_L", "cf_j_little03_R", "cf_j_hand_L", "cf_j_head",
            "cf_j_spine02", "cf_j_waist01", "cf_j_foot_L", "a_n_hair_pony", "cf_j_not_a_bone"];
        let mut resolved = 0usize;
        for name in wanted {
            let world = super::bone_world(Some(&body), head.as_ref(), name);
            let chain = super::attachment_transform_chain(Some(&body), head.as_ref(), name, &crate::pose::ident());
            if world.is_some() { resolved += 1; }
            eprintln!("JOINTS name={name} in_names={} world={} chain={}",
                body.names.iter().any(|n| n == name), world.is_some(), chain.is_some());
        }
        eprintln!("JOINTS wanted={} resolved={}", wanted.len(), resolved);
        assert!(body.names.len() > 100, "this card's body skeleton is too small to prove anything: {}", body.names.len());
    }

    /// **Every attach point the editor offers must actually resolve** -- and the list is now 91 entries, because
    /// 痛点 §8a(i) added the 36 body joints KK_MoreAccessoryParents offers (15 finger joints x L/R, the two
    /// buttock bones, two spine bones and the two toe bones; `InterfaceEntries.cs:57-83`, its own order).
    ///
    /// The measurement that made this safe to add is above: this card's body skeleton carries 604 bones, 163 of
    /// them `cf_j_*`, and `bone_world` / `attachment_transform_chain` find them by name -- so the names were
    /// already resolvable, what was missing was that the editor never offered them.
    ///
    /// A name nobody can resolve is the failure this gate exists for: the picker would offer it, the card would
    /// keep it, and the part would hang at the character's origin with nothing said.
    #[test]
    fn every_offered_attach_point_resolves_on_a_real_card() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/CharacterCards/CrowdAPNG/C001.png");
        let session = crate::oklib::open_test_card(&path, 0).unwrap();
        let body = crate::skel_export::bind_body(&session).expect("body skeleton");
        let head = session.head_rest.clone();
        let parents: serde_json::Value = serde_json::from_str(include_str!("../data/editor_accessory_parents.json")).unwrap();
        let rows = parents.as_array().unwrap();
        let keys: Vec<&str> = rows.iter().filter_map(|r| r["key"].as_str()).filter(|k| !k.is_empty()).collect();
        let joints = keys.iter().filter(|k| !k.starts_with("a_n_")).count();
        let missing: Vec<&&str> = keys.iter().filter(|k| super::bone_world(Some(&body), head.as_ref(), k).is_none()).collect();
        eprintln!("PARENTS offered={} body_joints={joints} unresolved={} missing={missing:?}", keys.len(), missing.len());
        assert_eq!(keys.len(), 90, "the list is 90 attach points plus the material default");
        assert_eq!(joints, 36, "36 of them are the body joints KK_MoreAccessoryParents offers");
        assert!(missing.is_empty(), "the editor offers attach points this card cannot resolve: {missing:?}");
        // Activity: a card whose skeleton answered nothing would also report "none missing".
        assert!(super::bone_world(Some(&body), head.as_ref(), "cf_j_index01_L").is_some(), "the finger joints are the point of this gate");
        assert!(super::bone_world(Some(&body), head.as_ref(), "cf_j_not_a_bone").is_none(), "a name nobody has must not resolve");
    }
}
