//! Catalog/material inputs for the native face create shader. Source kind,
//! not mouth pixels or the character name, determines texture row conversion.
use crate::{card::CardInfo, list::{ChaListCatalog, ListEntry}, face_create::{Inputs, Texture},
            unity::{MeshMaterial, TextureSampling}};
use std::{collections::HashMap, path::{Path, PathBuf}};

struct ImageSource { image: image::RgbaImage, sampling: TextureSampling, gpu: crate::clothes_gpu::Texture }
impl ImageSource {
    fn texture(&self, st: [f32; 4]) -> Texture<'_> {
        Texture { image: &self.image, sampling: self.sampling, st }
    }
}

fn source(game: &Path, entry: &ListEntry, ab: &str, name: &str) -> Option<ImageSource> {
    if name.is_empty() || name == "0" || ab.is_empty() || ab == "0" { return None; }
    let name = if super::character_hi_poly() { name.to_string() } else { format!("{name}_low") };
    // A missing texture here is normal and expected: a mod head's bundle (`chara/head_mod.unity3d`) ships its own
    // face mesh without `cf_face_00_t`/`_mc`, and the callers below fall back to the vanilla head bundle for exactly
    // those two. Reporting it from here printed "missing PNG" on every such card while nothing was wrong
    // (D:\KKS人物卡\素材包（1）, 2026-11-25), so whoever has the fallback reports it when that fails too.
    let png = super::png_in_runtime_row_order(game, entry, ab, &[&name])?;
    let sampling = super::named_texture_sampling(game, entry, ab, &[&name]).or_else(||{crate::ok_log!("face-create missing sampler {ab} {name}");None})?;
    let gpu=if super::sideloader_png(entry.extra.get("__zip").map(String::as_str),game,ab,&[&name]).is_some() {
        crate::face_create_gpu::png_texture(&png,sampling)?
    } else {super::named_texture_gpu(game,entry,ab,&name).or_else(||{crate::ok_log!("face-create missing GPU payload {ab} {name}");None})?};
    Some(ImageSource { image: crate::teximg::load_from_memory(&png).ok()?.into_rgba8(), sampling:gpu.sampling, gpu })
}

fn entry_ab(entry: &ListEntry, key: &str) -> String {
    // SetCreateTexture uses the exact list column. In particular AB=0
    // clears this slot; it cannot borrow the head prefab's MainAB.
    entry.info(key)
}

fn st(material: &MeshMaterial, slot: &str) -> [f32; 4] {
    std::array::from_fn(|i| material.float(&format!("{slot}_ST_{}", ["x","y","z","w"][i]))
        .unwrap_or(if i < 2 { 1. } else { 0. }))
}

/// Whether `Koikano/create_skinface` can produce a face wearing the card's skin colour from this head row.
///
/// The shader's tint is `source * ((1 + mask.r * (skin - 1)) * (1 + mask.g * (sub - 1))).max(mask.b)`: it needs a
/// main texture to tint and a colour mask to tint it by. A row naming neither (`MainTex`/`MainTexAB` = `0`) or no
/// mask leaves the factor at 1, and the bake returns the source untinted -- a white face over a body that carries
/// the skin colour from `create_skinbody`, which is what the head looking paler than everything below the neck was
/// (2026-11-30, Docs/ERROR_LOG.md). Neither case is this shader's job: the legacy compositor tints the head's own
/// texture with the skin colour, so `compose` hands those rows over to it.
fn bakes_a_tinted_face(main_name: &str, main_ab: &str, has_mask: bool) -> bool {
    main_name != "0" && main_ab != "0" && has_mask
}

/// **The shader names the face composite will accept, KKS always and KK behind a switch.**
///
/// The material is `cf_m_face_create` in both generations, but the shader on it is `Koikano/create_skinface`
/// in KKS and **`Shader Forge/create_head`** in KK -- and this function used to name only the KKS one, so
/// every KK card's face fell to `compose_face_texture_legacy`: a hand-written approximation that draws none
/// of the original's layers (cheek, lip line, two paints, mole). Measured 2026-12-12 by running the same CLI
/// against both trees: KKS reaches `path=create_skinface`, KK is refused here.
///
/// Accepting the KK spelling is the right direction, but it changes the face of **every** KK card at once --
/// the reader, conversions, and every face baseline measured so far -- and the create path also asks
/// questions the legacy path never asks (the create material and its textures), which an existing OK card
/// has not recorded. So it is a switch, default off, until two readings come back: the picture (does the face
/// move towards the original) and `ok_cards.lua verify` with the switch on (do existing cards still open).
/// `OK_FACE_CREATE_KK=1` turns it on.
pub(crate) fn kk_create_shader_enabled() -> bool {
    std::env::var("OK_FACE_CREATE_KK").is_ok_and(|v| v == "1")
}

/// The accepted names, in the order they are tried. Split from the switch so a test can ask the question
/// without touching the process environment (which every other test in this binary shares).
pub(crate) fn create_shader_names_for(kk: bool) -> &'static [&'static str] {
    if kk { &["Koikano/create_skinface", "Shader Forge/create_head"] }
    else { &["Koikano/create_skinface"] }
}

fn create_shader_names() -> &'static [&'static str] {
    create_shader_names_for(kk_create_shader_enabled())
}

pub(crate) fn compose(game: &Path, vanilla: &ChaListCatalog, mods: &ChaListCatalog,
    card: &CardInfo, skin: [f32; 4], skin_sub: [f32; 4], outfit: i32,
    guids: &HashMap<String, PathBuf>) -> Option<Vec<u8>> {
    let mut lists = HashMap::new();
    // The first silent exit of this function, and on a KK tree the one that fires: without the face's list
    // entry there is nothing to composite from, so the face falls to the legacy approximation -- which draws
    // none of the original's layers. Named here because `path=legacy` alone never said which of this
    // function's four exits took it (2026-12-12).
    let Some(entry) = super::resolve_face_entry(vanilla, card, guids, &mut lists) else {
        crate::ok_log!("ok-extract: FACECREATE-FALLBACK no face list entry resolved (head_id={}) -- \
                        the face takes the legacy approximation, which does not draw \
                        cheek/lipline/paint/mole as layers", card.head_id);
        return None;
    };
    let main_name = entry.main_tex.clone();
    let main_ab=entry_ab(&entry,"MainTexAB");
    // A head row with no create texture at all (`MainTex`/`MainTexAB` = 0, and the `cf_m_face_create` material has no
    // default for the slot either) has nothing for this shader to bake. Baking it anyway produced a WHITE face: the
    // create shader's skin tint is `source * ((1 + mask.r * (skin - 1)) * ...).max(mask.b)`, and with no colour mask
    // either that factor collapses to 1, so the face came out untinted while the body carried the card's skin colour
    // -- the head was visibly paler than everything below the neck (2026-11-30, `OK_DEBUG_FACE_CREATE=1` shows
    // `main=0@0 mask=@`). The legacy compositor tints the head's own texture with the skin colour for exactly this
    // case, so hand it over instead of baking white.
    let mut main = if main_name == "0" || main_ab == "0" {
        ImageSource{image:image::RgbaImage::from_pixel(1,1,image::Rgba([255;4])),
                    sampling:TextureSampling::default(),gpu:crate::clothes_gpu::Texture::white()}
    } else {
        source(game,&entry,&main_ab,&main_name)
            .or_else(|| (main_name == "cf_face_00_t").then(|| source(game, &entry, "chara/bo_head_00.unity3d", &main_name)).flatten())
            .or_else(|| { crate::ok_log!("ok-extract: face create main texture {main_name} is in neither {main_ab} nor the vanilla head bundle"); None })?
    };
    // Hooks.OverlayBlitImpl creates a temporary sRGB RT only for underlays.
    // Linear source bytes must first undergo that Blit before its overlay.
    if let Some(overlay) = super::ksox_overlay_png(card, outfit, 4) {
        let png = super::encode_png(&main.image)?;
        let png = if main.sampling.srgb { png } else { super::linear_texture_to_srgb_png(&png)? };
        let png = super::composite_overlay(&png, &overlay)?;
        main.image = crate::teximg::load_from_memory(&png).ok()?.into_rgba8();
        main.sampling.srgb = true;
        let mut authored=main.image.clone();image::imageops::flip_vertical_in_place(&mut authored);
        main.gpu=crate::clothes_gpu::Texture{data:authored.into_raw(),width:main.image.width(),height:main.image.height(),
            format:29,mips:1,sampling:main.sampling,aniso:0,bias:0.};
    }
    let mask_name = entry.info("ColorMaskTex");
    let mask_ab = entry_ab(&entry, "ColorMaskAB");
    let mask = source(game, &entry, &mask_ab, &mask_name)
        .or_else(|| (mask_name == "cf_face_00_mc").then(|| source(game, &entry, "chara/bo_head_00.unity3d", &mask_name)).flatten())
        .or_else(|| {
            // An empty name or AB is the catalog saying "no colour mask"; a named one that nothing holds is not.
            let asked = ![mask_name.as_str(), mask_ab.as_str()].iter().any(|s| s.is_empty() || *s == "0");
            if asked { crate::ok_log!("ok-extract: face create colour mask {mask_name} is in neither {mask_ab} nor the vanilla head bundle"); }
            None
        });
    // The skin colour this row cannot get from the shader is put on the source first, exactly where the legacy
    // compositor puts it (`tint_png(base, skin)` before the overlays), so the cheek, lipline and mole colours still
    // go on untinted. Doing it here and not by handing the row to the legacy compositor is deliberate: that
    // compositor asks questions of its own (`okLt override abdata/chara/thumb.unity3d` for heroine_klara), and an OK
    // card made before today has no answer for them, so it would stop opening. This way the pixels change and the
    // questions do not (2026-11-30).
    if !bakes_a_tinted_face(&main_name, &main_ab, mask.is_some()) {
        if std::env::var_os("OK_DEBUG_FACE_CREATE").is_some() {
            crate::ok_log!("FACECREATE head={} cannot be tinted by the shader (main={main_name}@{main_ab} mask={mask_name}@{mask_ab} found={}): tinting the source with the skin colour",
                card.head_id, mask.is_some());
        }
        if let Some(tinted) = super::encode_png(&main.image).and_then(|png| crate::unity::tint_png(&png, skin)) {
            main.image = crate::teximg::load_from_memory(&tinted).ok()?.into_rgba8();
            let mut authored = main.image.clone();
            image::imageops::flip_vertical_in_place(&mut authored);
            main.gpu = crate::clothes_gpu::Texture{data:authored.into_raw(),width:main.image.width(),height:main.image.height(),
                format:29,mips:1,sampling:main.sampling,aniso:0,bias:0.};
        }
    }
    let ab="chara/mm_base.unity3d";
    // Sideloader overrides individual assets. A partial mm_base replacement
    // containing only clothes assets cannot hide the vanilla face material.
    let candidate = |bytes:crate::unity::SourceBytes| {
        let bundle=crate::unity::parse_bundle_ref(&bytes);
        // Both rejections named. `Koikano/create_skinface` is the KKS spelling: a KK tree carries the same
        // material under its own shader name, and the comparison above then rejects it silently -- so every
        // KK card would take the legacy approximation with nothing in the log saying which test refused it
        // (2026-12-12; `path=legacy` names the outcome, never the reason).
        let Some(material)=bundle.material_named("cf_m_face_create") else {
            crate::ok_log!("ok-extract: FACECREATE-REJECT no material \"cf_m_face_create\" in this bundle");
            return None;
        };
        if !create_shader_names().contains(&material.shader.as_str()) {
            crate::ok_log!("ok-extract: FACECREATE-REJECT material cf_m_face_create has shader {:?}, \
                            not one of {:?}", material.shader, create_shader_names());
            return None;
        }
        Some((bytes,bundle,material))
    };
    let (bytes,bundle,material) = crate::mods::override_bundle(&game.join("mods"),ab).map(crate::unity::SourceBytes::from).and_then(candidate)
        .or_else(||crate::gamefs::read_source(game.join("abdata").join(ab)).ok().and_then(candidate))?;
    if !create_shader_names().contains(&material.shader.as_str()) { crate::ok_log!("face-create unexpected shader {}",material.shader);return None; }
    // **The create material's own slots, because accepting its shader's name is not the same as knowing it.**
    //
    // 2026-12-12: with KK's `Shader Forge/create_head` accepted, the composite came out magenta -- in the CLI
    // as well as in the reader (`FACECOMPOSITE rect_mean=(255,0,255)`), so the bake itself is wrong, not the
    // binding. The textures below are handed to the shader **positionally** (`textures=[mask, cheek, main,
    // lipline, paint0, paint_mask, paint1, mole, ...]`), an order taken from the KKS shader's registers. Two
    // generations' shaders share a material name and a job, not a register layout or a property set -- so
    // this prints what the material actually carries, which is the table that has to be compared before this
    // path can mean anything on KK.
    crate::ok_log!("ok-extract: FACECREATE-SLOTS shader={:?} tex_slots={:?} floats={:?} colors={:?}",
        material.shader,
        material.tex_slots.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>(),
        { let mut k: Vec<&String> = material.floats.keys().collect(); k.sort(); k },
        { let mut k: Vec<&String> = material.colors.keys().collect(); k.sort(); k });
    let paint_mask = material.slot("_paintmask").and_then(|name| {
        let (_, png) = crate::unity::named_png_from_bytes(bytes.clone(), &[name])?;
        let png = super::flip_runtime_blit_v(png);
        Some(ImageSource { image: crate::teximg::load_from_memory(&png).ok()?.into_rgba8(),
                           sampling: bundle.texture_sampling_named(name)?,gpu:bundle.texture_gpu_named(name)? })
    });
    let makeup = |cat, id, key: &str, property: &str| {
        let entry = super::face_detail_entry_for_property(vanilla, mods, card, guids, cat, id, Some(property))?;
        source(game, &entry, &entry.main_ab, &entry.info(key))
    };
    // ID zero is a genuine catalog row: ChangeCreateFaceTexture calls
    // SetCreateTexture for it, whose selected property can explicitly be null.
    let cheek = makeup(402, card.cheek_id, "CheekTex", "ChaFileMakeup.cheekId");
    let lipline = makeup(404, card.lip_line_id, "LiplineTex", "ChaFileFace.lipLineId");
    let paint = [makeup(405, card.paint_ids[0], "PaintTex", "ChaFileMakeup.PaintID1"),
                 makeup(405, card.paint_ids[1], "PaintTex", "ChaFileMakeup.PaintID2")];
    let mole = makeup(415, card.mole_id, "MoleTex", "ChaFileFace.moleId");
    let identity = [1.,1.,0.,0.];
    let paint_uv = card.paint_layouts.map(|l| [super::lerp_f(0.25,-0.25,l[0]),
        super::lerp_f(0.3,-0.3,l[1]),super::lerp_f(1.,-1.,l[2]),super::lerp_f(-8.,0.7,l[3])]);
    let l = card.mole_layout;
    let inputs = Inputs { main: main.texture(st(&material,"_MainTex")),
        mask: mask.as_ref().map(|s|s.texture(st(&material,"_ColorMask"))),
        cheek: cheek.as_ref().map(|s|s.texture(identity)), lipline: lipline.as_ref().map(|s|s.texture(identity)),
        paint: paint.each_ref().map(|s|s.as_ref().map(|s|s.texture(identity))),
        mole: mole.as_ref().map(|s|s.texture(identity)),
        paint_mask: paint_mask.as_ref().map(|s|s.texture(st(&material,"_paintmask"))),
        colors: [skin,skin_sub,card.paint_colors[0],card.cheek_color,card.lip_line_color,card.mole_color,card.paint_colors[1]],
        cheek_uv: material.color("_tex4uv")?,lipline_uv: material.color("_tex5uv")?,
        paint_uv,mole_uv:[super::lerp_f(0.25,-0.25,l[0]),super::lerp_f(0.3,-0.3,l[1]),0.,0.7*l[3]] };
    // OK_DEBUG_FACE_CREATE=1: which head row this card uses and what the create shader is fed. The colour mask is
    // what carries the skin tint in `Koikano/create_skinface` (t = 1 + (skin - 1) * mask.r), so a card whose face
    // comes out untinted while its body is tinted is first of all a question about this mask.
    if std::env::var_os("OK_DEBUG_FACE_CREATE").is_some() {
        let mean = |s: &ImageSource| {
            let n = s.image.pixels().len().max(1) as f64;
            let sum = s.image.pixels().fold([0f64; 4], |mut a, p| { for c in 0..4 { a[c] += p.0[c] as f64; } a });
            sum.map(|v| (v / n).round() as u32)
        };
        crate::ok_log!("FACECREATE head={} main={main_name}@{main_ab} mask={mask_name}@{mask_ab} mask_found={} main_mean={:?} mask_mean={:?} skin={skin:?} material_main={:?} material_mask={:?}",
            card.head_id, mask.is_some(), mean(&main), mask.as_ref().map(mean),
            material.slot("_MainTex"), material.slot("_ColorMask"));
    }
    // **Every layer of the face composite, with the rectangle and the colour it is drawn with.**
    //
    // "Do we draw the lip line at all?" is answered by reading `face_create::bake`: all six are drawn
    // (cheek, lip line, two paints, mole, plus the mask-modulated main), in the original's own order. That
    // leaves the harder question -- the line is thinner and lighter than the original's (~1 px / darkest 194
    // against ~3 px / 176, B line 2026-12-12, and measured identical at 1024 and 2048 so it is not
    // resolution). Thinner is a rectangle; lighter is a colour or an alpha. So this prints both per layer,
    // next to whether the texture was found: an absent layer and a layer drawn with a degenerate rect look
    // the same in the picture and nowhere else.
    if std::env::var_os("OK_FACE_LAYERS").is_some() || std::env::var_os("OK_CARD_TEX_SIZES").is_some() {
        let shape = |t: &Option<ImageSource>| t.as_ref()
            .map_or("absent".to_owned(), |s| format!("{}x{}", s.image.width(), s.image.height()));
        crate::ok_log!(
            "ok-extract: FACELAYERS head={} cheek={} uv={:?} col={:?} | lipline={} uv={:?} col={:?} \
             | paint0={} uv={:?} col={:?} | paint1={} uv={:?} col={:?} | mole={} uv={:?} col={:?} \
             | paint_mask={} (colours are the card's raw sRGB values; `face_create::bake` decodes them)",
            card.head_id,
            shape(&cheek), inputs.cheek_uv, inputs.colors[3],
            shape(&lipline), inputs.lipline_uv, inputs.colors[4],
            shape(&paint[0]), inputs.paint_uv[0], inputs.colors[2],
            shape(&paint[1]), inputs.paint_uv[1], inputs.colors[6],
            shape(&mole), inputs.mole_uv, inputs.colors[5],
            shape(&paint_mask));
    }
    let size = if super::character_hi_poly() { 1024 } else { 512 };
    let transparent=||{let mut t=crate::clothes_gpu::Texture::white();t.data=vec![0;4];t};
    let overlay=|s:&Option<ImageSource>|s.as_ref().map(|s|s.gpu.clone()).unwrap_or_else(transparent);
    let textures=[mask.as_ref().map(|s|s.gpu.clone()).unwrap_or_else(crate::clothes_gpu::Texture::white),
        overlay(&cheek),main.gpu.clone(),overlay(&lipline),overlay(&paint[0]),
        paint_mask.as_ref().map(|s|s.gpu.clone()).unwrap_or_else(crate::clothes_gpu::Texture::white),overlay(&paint[1]),overlay(&mole)];
    // **Say why we are about to fall back.** A `?` here hands the face to `compose_face_texture_legacy`, a
    // hand-written approximation that does NOT draw the original's layer set (cheek, lip line, two paints,
    // mole, each with its own rect and colour) -- it tints the base texture and fills the mouth cavity. So
    // the fallback is not a small loss of fidelity, it is a different composite, and until 2026-12-12 the
    // only trace of it was `face compose path=legacy` with no reason attached. `Koikano/create_skinface` is
    // the KKS shader name; a KK tree may not carry it at all, in which case every KK card takes the
    // approximation and no reading says so.
    // Every accepted name, in order, on both bundles -- the same list the material test uses. Naming the
    // KKS spelling here alone was the second gate a KK card would have failed even once the first accepted
    // it, which is why these two sites move together.
    let find_shader=|b:&crate::unity::ParsedBundle| create_shader_names().iter()
        .find_map(|name| b.shader_pixel_dxbc_named(name));
    let shader=match find_shader(&bundle)
        .or_else(||crate::gamefs::read_source(game.join("abdata").join(ab)).ok()
            .and_then(|b|find_shader(&crate::unity::parse_bundle_ref(&b)))) {
        Some(s)=>s,
        None=>{
            crate::ok_log!("ok-extract: FACECREATE-FALLBACK no \"Koikano/create_skinface\" pixel shader in \
                            the head bundle or {} -- the face takes the legacy approximation, which does not \
                            draw cheek/lipline/paint/mole as layers", ab);
            return None;
        }
    };
    // The third silent exit, and the one a CLI run always takes: this composite is baked on the GPU, so
    // without a device there is no create path at all. That matters for what a CLI reading can and cannot
    // say about the face -- `ok-extract` on its own can only ever show the legacy approximation.
    let Some(quality)=crate::clothes_gpu::quality(game) else {
        crate::ok_log!("ok-extract: FACECREATE-FALLBACK no GPU compositing quality for {} -- the face takes \
                        the legacy approximation, which does not draw cheek/lipline/paint/mole as layers",
            game.display());
        return None;
    };
    let png=match crate::face_create_gpu::bake(&shader,&textures,&inputs,size,size,quality) {
        Ok(png)=>png,Err(error)=>{crate::ok_log!("ok-extract: native face create GPU failed: {error}");return None;}
    };
    if let Some(overlay) = super::ksox_overlay_png(card,outfit,2) {
        super::composite_overlay(&png,&overlay)
    } else { Some(png) }
}
#[cfg(test)]
mod kk_create_shader_tests {
    use super::{create_shader_names_for, kk_create_shader_enabled};

    /// **Off by default, and both sites ask the same list.**
    ///
    /// The switch exists because accepting KK's spelling changes every KK card's face at once, so the gate
    /// has to hold two things: that nothing changes until someone asks (the default), and that the two places
    /// which test a shader name -- the material and the pixel DXBC -- cannot drift apart again. The second
    /// mattered: naming KKS alone in the DXBC lookup would have failed a KK card at the *second* gate even
    /// after the first accepted it, and that failure would have looked like "the switch does not work".
    #[test]
    fn the_kk_spelling_is_off_by_default_and_both_sites_share_the_list() {
        assert_eq!(create_shader_names_for(false), ["Koikano/create_skinface"],
            "with the switch off only the KKS spelling is accepted, so no card's face changes");
        assert_eq!(create_shader_names_for(true),
            ["Koikano/create_skinface", "Shader Forge/create_head"],
            "with it on, KK's own spelling is accepted too (measured on the KK tree, 2026-12-12)");
        assert!(!kk_create_shader_enabled() || std::env::var_os("OK_FACE_CREATE_KK").is_some(),
            "the switch may only be on when its variable is set");

        let source = include_str!("face_create_source.rs");
        // Nobody may compare a shader name against a literal here again: both tests go through the list.
        let literals = source.matches(concat!("shader != \"Koi", "kano/create_skinface\"")).count()
            + source.matches(concat!("dxbc_named(\"Koi", "kano/create_skinface\")")).count();
        assert_eq!(literals, 0,
            "a shader-name test is hard-coded to the KKS spelling again -- that is the shape that kept every \
             KK card on the legacy approximation, and it is invisible because the reject was silent");
    }
}

#[cfg(test)]
mod tinted_face_tests {
    use super::bakes_a_tinted_face;

    /// The two shapes of head row this shader cannot tint. The second one (a main texture but no colour mask) is the
    /// one no card of the 39 sampled on 2026-11-30 happened to have: it is here because the sample is not the rule,
    /// and because baking it would put another white face into every card converted from such a row.
    #[test]
    fn a_row_without_a_main_texture_or_without_a_colour_mask_is_not_baked() {
        assert!(bakes_a_tinted_face("cf_face_00_t", "chara/bo_head_00.unity3d", true),
            "an ordinary head row: main texture, colour mask, so the create shader tints it");
        assert!(!bakes_a_tinted_face("0", "0", true), "no create texture at all");
        assert!(!bakes_a_tinted_face("cf_face_00_t", "0", true), "the row clears the bundle, so there is no texture");
        assert!(!bakes_a_tinted_face("0", "chara/bo_head_00.unity3d", true), "the row clears the texture name");
        assert!(!bakes_a_tinted_face("cf_face_00_t", "chara/bo_head_00.unity3d", false),
            "a main texture but no colour mask: the tint factor stays 1 and the face comes out untinted");
    }
}
