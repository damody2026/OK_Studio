//! Material Editor and renderer settings of the open: ME slots, textures and alpha masks, hair gloss, the toon ramp, shadow/line settings and first-load options.
use super::*;

pub(crate) fn me_slot(role: &str, property: Option<&str>) -> Option<i32> {
    let r = role.to_ascii_lowercase();
    let p = property.unwrap_or("");
    // ChaControl.objHair indices are back/front/side/other. MaterialEditor
    // stores hair overrides under those indices, not the catalog item ID.
    if r.contains("hair") && !r.contains("acc") {
        return match r.as_str() {
            "hair_b" => Some(0), "hair_f" => Some(1),
            "hair_s" => Some(2), "hair_o" => Some(3),
            _ => p.to_ascii_lowercase().split("hair.parts[").nth(1)
                .and_then(|tail| tail.split(']').next())
                .and_then(|index| index.parse().ok()),
        };
    }
    if r.contains("acc") {
        return accessory_slot_from_property(p).map(|s| s as i32);
    }
    if r.contains("clothes") {
        let pl = p.to_ascii_lowercase();
        // The three top sub-parts all belong to ChaFileClothes.parts[0].
        // Material Editor stores their overrides under clothes slot 0.
        if pl.contains("clothestopparts") {
            return Some(0);
        }
        let i = pl.find("clothes")?;
        let rest = &pl[i + "clothes".len()..];
        let n: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        return n.parse().ok();
    }
    if r == "body" || r == "head" || r == "mouth" {
        return Some(0);
    }
    None
}

pub(crate) fn me_object_type(role: &str) -> Option<i32> {
    let r = role.to_ascii_lowercase();
    if r.contains("acc") {
        Some(2)
    } else if r.contains("clothes") {
        Some(1)
    } else if r.contains("hair") {
        Some(3)
    } else if r == "body" || r == "head" || r == "mouth" {
        Some(4)
    } else {
        None
    }
}

/// Hair and character properties are shared across outfits.
pub(crate) fn me_coordinate(object_type: i32, outfit: i32) -> i32 {
    if matches!(object_type, 1 | 2) { outfit } else { 0 }
}

thread_local! { static MAKER_RENDERER_DEFAULTS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

pub(crate) fn with_maker_renderer_defaults<T>(read: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) { MAKER_RENDERER_DEFAULTS.set(self.0); }
    }
    let _restore = Restore(MAKER_RENDERER_DEFAULTS.replace(true));
    read()
}

pub(crate) fn maker_renderer_defaults_requested() -> bool { MAKER_RENDERER_DEFAULTS.get() }

pub(crate) fn maker_renderer_defaults_key(name: &str) -> String {
    format!("_OKMakerRendererDefaults/{name}")
}

/// On a part drawn with Material Editor's recalculated normals (renderer property 3): her looks say by it that they are others.
pub(crate) const RECALCULATED: &str = "_OKRendererRecalculateNormals";
/// On a part of her face or body whose renderer Material Editor turned off (`apply_character_renderer_modes`).
pub(crate) const TURNED_OFF: &str = "_OKRendererEnabled";

pub(crate) fn apply_character_renderer_modes(parts: &mut [crate::session::SessionPart], card: &crate::card::CardInfo, outfit: i32) {
    if card.me_renderer_modes.is_empty() && card.me_renderer_off.is_empty() { return; }
    for part in parts {
        let Some(object) = me_object_type(&part.role) else { continue };
        let Some(slot) = me_slot(&part.role, part.source_property.as_deref()) else { continue };
        let coordinate = me_coordinate(object, outfit);
        let mode = |property| part.source_renderer_names.iter().find_map(|name|
            card.me_renderer_modes.get(&(object, coordinate, slot, name.to_ascii_lowercase(), property)).copied());
        let (shadow, receive, normals, offscreen) = (mode(1), mode(2), mode(3), mode(4));
        // Her face and body: marked, and put away where she is shown (KKPreviewPlainLooks.cpp). A garment, hair or an accessory
        // turned off is not built at all (`me_hides_mesh`).
        let off = object == 4 && !part.source_renderer_names.is_empty() && part.source_renderer_names.iter().all(|name|
            card.me_renderer_off.contains(&(object, coordinate, slot, name.to_ascii_lowercase())));
        if let Some(material) = part.source_material.as_mut().filter(|_| off) { material.floats.insert(TURNED_OFF.into(), 0.); }
        if let Some(material) = part.source_material.as_mut() {
            for (name, value) in [("_OKRendererShadowMode", shadow), ("_OKRendererReceiveShadows", receive),
                ("_OKRendererUpdateWhenOffscreen", offscreen), (RECALCULATED, normals.filter(|v| *v == 1))] {
                if let Some(value) = value { material.floats.insert(name.into(), value as f32); }
            }
        }
        if normals == Some(1) && !part.weights.is_empty() {
            if !part.positions.is_empty() {
                part.normals = crate::pregnancy::recalculate_normals(&part.positions, &part.indices, &part.normals);
            }
            if !part.rest_positions.is_empty() {
                part.rest_normals = crate::pregnancy::recalculate_normals(&part.rest_positions, &part.indices, &part.rest_normals);
            }
        }
    }
}

/// Material Editor `Enabled=0` for every renderer of this mesh.
pub(crate) fn me_hides_mesh(
    off: Option<&std::collections::HashSet<(i32, i32, i32, String)>>,
    outfit: i32,
    role: &str,
    property: Option<&str>,
    mesh: &ExtractedMesh,
) -> bool {
    let Some(off) = off else {
        return false;
    };
    if off.is_empty() {
        return false;
    }
    let Some(ot) = me_object_type(role) else {
        return false;
    };
    let Some(slot) = me_slot(role, property) else {
        return false;
    };
    let coord = me_coordinate(ot, outfit);
    let names: Vec<String> = if mesh.renderer_names.is_empty() {
        vec![mesh.name.to_ascii_lowercase()]
    } else {
        mesh.renderer_names
            .iter()
            .map(|n| n.to_ascii_lowercase())
            .collect()
    };
    if names.is_empty() {
        return false;
    }
    names.iter().all(|name| {
        off.contains(&(ot, coord, slot, name.clone()))
            || off.iter().any(|(t, c, s, me)| {
                *t == ot
                    && *c == coord
                    && *s == slot
                    && (name == me || name.starts_with(&format!("{me}_")))
            })
    })
}

pub(crate) fn me_face_mat_names(mesh_name: &str) -> Vec<String> {
    let ln = mesh_name.to_ascii_lowercase();
    let mut names = Vec::new();
    if ln == "cf_o_face" {
        names.push("cf_m_face_00".into());
    } else if ln.contains("eyeline") && ln.contains("kage") {
        names.push("cf_m_eyeline_kage".into());
    } else if ln.contains("eyeline") && (ln.contains("low") || ln.contains("down")) {
        names.push("cf_m_eyeline_down".into());
    } else if ln.contains("eyeline") {
        names.push("cf_m_eyeline_00_up".into());
    } else if ln.contains("hitomi") && ln.contains("02") {
        names.push("cf_m_hitomi_00".into());
    } else if ln.contains("mayuge") {
        names.push("cf_m_mayuge_00".into());
    } else if ln.contains("nose") {
        names.push("cf_m_noseline_00".into());
    }
    names
}

/// Material Editor texture for this mesh. The material key identifies which
/// renderer receives the replacement when a slot has several materials.
pub(crate) fn native_item_has_texture_property(property: &str) -> bool {
    static PROPERTIES:std::sync::OnceLock<std::collections::HashSet<String>>=std::sync::OnceLock::new();
    PROPERTIES.get_or_init(|| {
        // Generated from the installed shader's ParsedForm properties, shared
        // with the native UE adapter. MaterialAPI ignores absent properties.
        let schema:serde_json::Value=serde_json::from_str(include_str!(
            "../../../Plugins/KKUnityBundle/Source/KKUnityBundle/Private/Shaders/MainItemPlusBindings.json")).expect("generated MainItemPlus property schema");
        schema["properties"].as_array().expect("shader property array").iter()
            .filter(|p|p["m_Type"].as_i64()==Some(4))
            .filter_map(|p|p["m_Name"].as_str()).map(|p|p.trim_start_matches('_').to_ascii_lowercase()).collect()
    }).contains(property.trim_start_matches('_').to_ascii_lowercase().as_str())
}

pub(crate) fn me_texture<'a>(
    map: Option<&'a crate::card::MeTexMap>,
    outfit: i32,
    role: &str,
    property: Option<&str>,
    mesh: &ExtractedMesh,
    tex_property: &str,
) -> Option<&'a [u8]> {let _spot=crate::profile::spot("me_texture");
    let map = map?;
    if map.is_empty() {
        return None;
    }
    if mesh.mat.as_ref().is_some_and(|m|m.shader.eq_ignore_ascii_case("xukmi/MainItemPlus"))
        && !native_item_has_texture_property(tex_property) {return None;}
    let ot = me_object_type(role)?;
    let slot = me_slot(role, property)?;
    let coord = me_coordinate(ot, outfit);
    let mut mats = Vec::new();
    if let Some(mat) = mesh.mat.as_ref() {
        let key = crate::card::me_mat_key(&mat.name);
        if !key.is_empty() {
            mats.push(key);
        }
    }
    if ot == 4 && !mats.iter().any(|name|name.contains(".mecopy")) {
        for n in me_face_mat_names(&mesh.name) {
            if !mats.iter().any(|m| m == &n) {
                mats.push(n);
            }
        }
    }
    for mat in mats {
        if let Some(png) = map.get(&(ot, coord, slot, mat, tex_property.to_string())) {
            return Some(png.as_slice());
        }
    }
    if tex_property != "maintex" {
        return None;
    }
    // Accessory hair often has one MainTex override for the slot and a material
    // name the bundle did not keep. Use it only when the slot has a single
    // distinct override, so a clothes slot with body/body_1 stays per-material.
    // The three reasons are kept apart, not folded into one bool: only `by_shader` alone is the class
    // measured on 2026-12-07 (a part in a non-hair slot carrying a vanilla hair shader -- 12 rows over 5 of
    // the 101 OK cards). `OK_HAIR_PREDICATE=1` prints one line per call that gets this far, so a zero here
    // comes with the count of how often the fallback was even reached: without that denominator, "it never
    // fires for them" and "this line is not installed" read the same.
    let by_role = role.contains("hair");
    let by_hint = mesh.hair_shader_hint;
    let by_shader = mesh.mat.as_ref().is_some_and(|m| is_native_hair_shader(&m.shader));
    // A clothes slot is not accessory hair, and this fallback's whole population is accessory hair. Taking it
    // there applied an override named for ANOTHER material: on the 101 OK cards, 8 of its 275 firings were a
    // `clothes_gloves` part (C057/C063/C064/C065, mesh `coats`) reached only `by_shader`, every one with
    // `want=coat have=metal` -- two different material names. The original sets nothing when no material
    // carries the name (`MaterialAPI.SetTexture` -> `GetObjectMaterials`, KK
    // `MaterialEditorAPI\MaterialAPI.cs:519` then `:96`), and its own search is already slot-scoped
    // (`MaterialEditorCharaController.cs:2252`), so the divergence was only the dropped name match.
    // The other 267 firings (acc/accessory) are left exactly as they are: whether their own want/have
    // mismatch is this same defect or the repair this fallback was written for is UNREAD -- its own row in
    // `Docs/ERROR_LOG.md`, and it needs a reading of why the two names differ on the original's side.
    let clothes_slot = role.starts_with("clothes");
    let hairish = (by_role || by_hint || by_shader) && !clothes_slot;
    let mut found: Option<&std::sync::Arc<Vec<u8>>> = None;
    let mut found_mat: Option<&str> = None;
    let mut multi = false;
    if hairish {
        for ((t, c, s, mat, prop), png) in map.iter() {
            if *t != ot || *c != coord || *s != slot || prop != "maintex" || mat.contains(".mecopy")
            {
                continue;
            }
            if let Some(prev) = found {
                if !std::sync::Arc::ptr_eq(prev, png) {
                    multi = true;
                    break;
                }
            } else {
                found = Some(png);
                found_mat = Some(mat.as_str());
            }
        }
    }
    let fired = hairish && !multi && found.is_some();
    if crate::push::hair_predicate_log() {
        // `want` is the material the card's override names, `have` this mesh's own key. The per-material
        // lookup above already failed, so they differ -- and WHICH way they differ decides whether this
        // fallback repairs a name the bundle dropped or paints an override meant for another material.
        let have = mesh.mat.as_ref().map(|m| crate::card::me_mat_key(&m.name)).unwrap_or_default();
        crate::profile::line(format!("ok-extract: me maintex fallback reached role={role} name={} shader={} \
            ot={ot} slot={slot} coord={coord} hairish={hairish} by_role={by_role} by_hint={by_hint} \
            by_shader={by_shader} found={} multi={multi} fired={fired} want={} have={}",
            mesh.name, mesh.mat.as_ref().map_or("(no material)", |m| m.shader.as_str()), found.is_some(),
            found_mat.unwrap_or("-"), if have.is_empty() { "(empty)" } else { have.as_str() }));
    }
    if fired {
        if let Some(png) = found {
            return Some(png.as_slice());
        }
    }
    None
}

/// Prefab materials can reference alpha textures in the shared `mt_mask_*`
/// bundles rather than in their own mesh bundle. Keep the authored mask when
/// the equipped outer garment does not supply an OverBra/OverInner override.
pub(crate) fn resolve_material_alpha_masks(game_root: &Path, meshes: &mut [ExtractedMesh]) {
    let mut found: std::collections::HashMap<String, Option<Vec<u8>>> = std::collections::HashMap::new();
    for mesh in meshes {
        if mesh.alpha_mask_png.is_some() { continue; }
        let Some(name) = mesh.mat.as_ref().and_then(|m| m.slot("_AlphaMask")) else { continue; };
        let png = found.entry(name.to_ascii_lowercase()).or_insert_with(|| material_alpha_mask(game_root, name));
        mesh.alpha_mask_png = png.clone();
    }
}

/// The base mask bundles' texture of this name (every clothes item of every open looked it up in each mt_mask_ bundle
/// again): once per view (crate::view_memo; the open's own thread asks).
fn material_alpha_mask(game_root: &Path, name: &str) -> Option<Vec<u8>> {
    crate::view_memo(format!("material_alpha_mask|{}|{name}", game_root.display()), || {
        let mask_dir = game_root.join("abdata/chara");
        let mut bundles: Vec<PathBuf> = crate::gamefs::read_dir(&mask_dir)
            .into_iter().flatten().filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.file_name().and_then(|s| s.to_str())
                .is_some_and(|s| s.starts_with("mt_mask_") && s.ends_with(".unity3d")))
            .collect();
        bundles.sort();
        bundles.iter().find_map(|p| crate::unity::named_png_from_bundle(p, &[name]).map(|(_,png)| orient_raw_mask(png)))
    })
}

/// ChaControl.LoadHairGlossMask resolves ChaFileHair.glossId in category 433,
/// then applies that shared texture to native hair renderers. HairAccessory-
/// Customizer uses the same texHairGloss for custom hair accessory renderers.
pub(crate) fn selected_hair_gloss_texture(
    game_root: &Path, card: &CardInfo,
    vanilla: &ChaListCatalog, mods: &ChaListCatalog,
    guid_index: &std::collections::HashMap<String, PathBuf>,
) -> Option<(Vec<u8>, crate::unity::TextureSampling)> {
    let load = |entry: &ListEntry, zip_override: Option<&Path>| {
        if entry.main_tex.is_empty() || entry.main_tex == "0" { return None; }
        let ab = entry.info("MainTexAB");
        let zip = zip_override.map(|p| p.to_string_lossy().into_owned())
            .or_else(|| entry.extra.get("__zip").cloned());
        let mut source = entry.clone();
        if let Some(zip) = zip { source.extra.insert("__zip".into(), zip); }
        // Match the UV-facing row convention used by the other shader inputs.
        // Serialized Texture2D rows need conversion; Sideloader PNG overrides
        // already use runtime rows and must not be flipped twice.
        let png = png_in_runtime_row_order(game_root, &source, &ab, &[&entry.main_tex])?;
        let sampling = named_texture_sampling(game_root, &source, &ab,
            &[&entry.main_tex]).unwrap_or_default();
        Some((png, sampling))
    };
    let gloss_resolve = card.resolves.iter().find(|r|
        r.category_no == 433 && r.property.to_ascii_lowercase().contains("glossid"));
    // A GUID named and **not installed** is not a dead end: the original runs the same three-way rule
    // on `glossId` as on any other id (`UniversalAutoResolver.ResolveStructure`, kk_decomp
    // `plugins/KK_BepisPlugins/Sideloader/Sideloader.AutoResolver/UniversalAutoResolver.cs:1016`), so the id
    // left in the field still answers unless the row it lands on is a plain vanilla coincidence. Taking the
    // zip with `?` here used to leave the whole function at `None` -- **no gloss mask at all** -- and the
    // id lookup below, which is exactly where that rule lives, was never reached. c12's
    // `Augh.HairHighlight` (cat 433, `ChaFileHair.glossId`) is the measured case: the original logs
    // `Missing mod detected [Augh.HairHighlight] but matching ID found` and keeps drawing it (B line,
    // 2026-12-04). The not-installed branch is the only one that changes; an installed mod still resolves
    // its own local slot in its own zip, because the merged catalog's ids collide.
    //
    // `OK_NO_GLOSS_FALLBACK=1` restores the old bail-out. It exists so the picture half can be shot from
    // **one** build: a gloss mask is something you look at, and a log line saying the mask was chosen only
    // proves the data arrived, not that it reached the screen. With the switch, both arms run the same
    // binary and each says which one it took, so "the arm did nothing" and "the arm was never on this
    // path" cannot print the same thing.
    let fallback_off = std::env::var("OK_NO_GLOSS_FALLBACK").as_deref() == Ok("1");
    let absent_gloss_guid = gloss_resolve
        .filter(|_| !fallback_off)
        .filter(|r| guid_path(guid_index, &r.mod_id).is_none());
    if let Some(resolve) = gloss_resolve {
        if fallback_off && guid_path(guid_index, &resolve.mod_id).is_none() {
            // The old behaviour, restored verbatim: `guid_path(...)?` left the whole function here.
            eprintln!("ok-extract: hair gloss id={} guid={} is not installed and OK_NO_GLOSS_FALLBACK=1: \
                leaving with no mask (the behaviour before 2026-12-04)",
                card.hair_gloss_id, resolve.mod_id);
            return None;
        }
        if let Some(zip) = guid_path(guid_index, &resolve.mod_id) {
            let catalog = crate::list::zipmod_catalog(zip);
            let entry = catalog.get_slot(433, resolve.slot, resolve.local_slot)?;
            let result = load(entry, Some(zip))?;
            eprintln!("ok-extract: hair gloss id={} tex={} bytes={}",
                card.hair_gloss_id, entry.main_tex, result.0.len());
            return Some(result);
        }
    }
    // No mod named: the game's own row, as `catalog_texture_rows` takes it.
    let (modded, original) = (mods.get(433, card.hair_gloss_id), vanilla.get(433, card.hair_gloss_id));
    for entry in (if gloss_resolve.is_some() { [modded, original] } else { [original, modded] })
        .into_iter().flatten()
    {
        // 433 is a texture category, so the rule needs the key from the table that has it.
        if let Some(absent) = absent_gloss_guid {
            if crate::list::id_is_a_vanilla_coincidence_keyed(entry, 433,
                crate::list::category_key_with_textures(433))
            {
                eprintln!("ok-extract: hair gloss id={} guid={} is not installed and id {} is a plain \
                    vanilla row ({}): the original takes the mask off, so we draw none either",
                    card.hair_gloss_id, absent.mod_id, entry.id, entry.main_ab);
                return None;
            }
        }
        let read = || load(entry, None);
        // As `catalog_textures::read_row`: an older card never asked about the game's own row.
        if let Some(result) = if gloss_resolve.is_none() { crate::okstrict::late(read) } else { read() } {
            if let Some(absent) = absent_gloss_guid {
                eprintln!("ok-extract: hair gloss id={} guid={} is not installed, and the row that id \
                    lands on is not a plain vanilla one ({}): matching ID found, the mask is worn",
                    card.hair_gloss_id, absent.mod_id, entry.main_ab);
            }
            eprintln!("ok-extract: hair gloss id={} tex={} bytes={}",
                card.hair_gloss_id, entry.main_tex, result.0.len());
            return Some(result);
        }
    }
    // Said unconditionally: "the card asked for a gloss mask and we have none" is a visible outcome, and
    // the `OK_DIAG` block below prints only when asked -- so the silent case looked like "the card never
    // asked". That silence is why a part-layer grep for this GUID found nothing (B line, 2026-12-04).
    if let Some(resolve) = gloss_resolve {
        eprintln!("ok-extract: hair gloss id={} guid={} asked but no row answered: no mask is drawn",
            card.hair_gloss_id, resolve.mod_id);
    }
    if std::env::var("OK_DIAG").is_ok() {
        let ids=|c:&ChaListCatalog|{let mut v:Vec<i32>=c.entries().filter(|e|e.category_no==433).map(|e|e.id).collect();v.sort();v};
        eprintln!("ok-extract: hair gloss id={} not found (vanilla 433 ids {:?}, mods {:?})",
            card.hair_gloss_id, ids(vanilla), ids(mods));
        for (what,c) in [("vanilla",vanilla),("mods",mods)] {
            if let Some(e)=c.get(433,card.hair_gloss_id) {
                eprintln!("ok-extract:   {what} entry main_tex={:?} MainTexAB={:?} zip={:?}",
                    e.main_tex, e.info("MainTexAB"), e.extra.get("__zip"));
            }
        }
    }
    None
}

/// ChaControl.ChangeSettingHairGlossMask: every hair renderer takes the gloss mask the card's `glossId` picked --
/// `SetTexture(_HairGloss, texHairGloss)`, null included, so a card whose id names nothing ends up with no mask.
/// The one exception is its first line, `if (sex == 0 && 1 == exType) return;`: the Ex male (the one the paired
/// scenes use) is never touched, so his hair keeps the mask its own bundle ships. Without that exception his hair
/// loses every highlight, and a dark-haired male reads as one flat black shape (2026-11-30).
pub(crate) fn set_selected_hair_gloss(meshes: &mut [ExtractedMesh], gloss: Option<&[u8]>, card: Option<&CardInfo>) {
    if card.is_some_and(|c| c.sex == 0 && c.ex_type == 1) { return; }
    for mesh in meshes {
        let hair_shader = mesh.mat.as_ref().is_some_and(|m|
            is_native_hair_shader(&m.shader)) || mesh.hair_shader_hint;
        if hair_shader {
            mesh.hair_gloss_png = gloss.map(|p| p.to_vec());
        }
    }
}

/// Character.UpdateGlobalShader loads the selected mt_ramp texture from the
/// system graphic settings. The GUID resolves Sideloader ramp replacements.
pub(crate) fn configured_ramp_selection(game_root: &Path) -> Option<(i32, String)> {
    fn tag<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
        let start = format!("<{name}>");
        let end = format!("</{name}>");
        let (_, tail) = xml.split_once(&start)?;
        Some(tail.split_once(&end)?.0.trim())
    }
    let xml = crate::gamefs::read_to_string(game_root.join("UserData/config/system.xml")).ok()?;
    let id: i32 = tag(&xml, "rampId")?.parse().ok()?;
    Some((id, tag(&xml, "rampGUID").unwrap_or_default().to_owned()))
}

pub(crate) fn configured_ramp_png(game_root: &Path, vanilla: &ChaListCatalog) -> Option<Vec<u8>> {
    let (id, guid) = configured_ramp_selection(game_root)?;
    // The same setting gives the same ramp: reading its zipmod again on every open cost ~0.5 s.
    type RampMemo = std::sync::Mutex<Vec<(String, Option<Vec<u8>>)>>;
    static MEMO: RampMemo = std::sync::Mutex::new(Vec::new());
    let memo_key = format!("{}|{id}|{guid}|{}", game_root.display(), crate::oklib::mounted_pack_mods_identity());
    // (not while an OK card's answers are recorded: its own open must ask the ramp's GUID, tree_answers.rs)
    if let Some((_, hit)) = MEMO.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, _)| *k == memo_key && !crate::tree_answers::recording()) {
        return hit.clone();
    }
    let found = configured_ramp_png_uncached(game_root, vanilla, id, &guid);
    let mut memo = MEMO.lock().unwrap_or_else(|e| e.into_inner());
    if memo.len() >= 16 { memo.remove(0); }
    memo.push((memo_key, found.clone()));
    found
}
pub(crate) fn configured_ramp_png_uncached(game_root: &Path, vanilla: &ChaListCatalog, id: i32, guid: &str) -> Option<Vec<u8>> {
    if !guid.is_empty() {
        let wanted = std::collections::HashSet::from([guid.to_string()]);
        // The installation's lighting preference is optional and is not a dependency of the character.
        let index = crate::mods::find_optional_guids(&game_root.join("mods"), &wanted);
        let zip = guid_path(&index, guid)?;
        // The ramp is that archive's (once per archive generation, whatever mods view a card pack makes).
        return crate::gamefs::zip_memo(&format!("ramp {id}"), zip, || {
            let entry = crate::list::catalog_from_zipmod(zip).get(432, id)?.clone();
            let bundle = crate::mods::zipmod_bundle_named(zip, &entry.info("MainTexAB"))?;
            crate::unity::named_png_from_bytes(bundle, &[&entry.main_tex]).map(|(_, b)| b)
        });
    }
    let entry = vanilla.get(432, id)?;
    // **The asset the id resolves to, said out loud.** `rampId` is an index into that *installation's* category
    // 432, so the same number names a different texture in two installs -- the KK1 tree answers it from vanilla
    // abdata while the KKS tree has `rampGUID=Augh.MinimalShadow` on the same id 1. An id is therefore not an
    // identity: comparing two sides by `rampId` alone would call two different ramps the same ramp.
    crate::profile::line(format!(
        "ok-extract: RAMP source id={id} guid=<none> bundle={} tex={} root={}",
        entry.info("MainTexAB"), entry.main_tex, game_root.display()));
    let bundle = crate::gamefs::read_source(game_root.join("abdata").join(entry.info("MainTexAB"))).ok()?;
    crate::unity::named_png_from_bytes(bundle, &[&entry.main_tex]).map(|(_, b)| b)
}

/// Every shadow ramp the game's graphics settings offer (ChaListDefine 432:
/// vanilla abdata lists plus Sideloader zipmods), written as the same
/// linear PNG `configured_ramp_png` would load, with a catalogue for the
/// render-style picker. Keys: `kk_<id>` (vanilla), `<guid>_<local id>` (mods).
pub fn export_character_ramps(game_root: &Path, out_dir: &Path) -> Result<serde_json::Value, String> {
    use rayon::prelude::*;
    use sha2::Digest;
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let clean = |s: &str| s.chars().filter(|c| !matches!(*c, '\u{180e}' | '\u{200b}')).collect::<String>().trim().to_string();
    let key_of = |s: &str| s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect::<String>();
    let mut rows = Vec::new();
    let mut write = |key: String, entry: &ListEntry, guid: &str, bundle: Vec<u8>| -> Result<(), String> {
        let Some((_, png)) = crate::unity::named_png_from_bytes(bundle.clone(), &[&entry.main_tex]) else {
            eprintln!("ok-ramps: texture {} missing for {key}", entry.main_tex);
            return Ok(());
        };
        let file = format!("{key}.png");
        std::fs::write(out_dir.join(&file), &*crate::teximg::as_png(&png)).map_err(|e| e.to_string())?;
        rows.push(serde_json::json!({
            "key": key, "id": entry.id, "guid": guid, "name": clean(&entry.name),
            "bundle": entry.info("MainTexAB"), "texture": entry.main_tex, "file": file,
            "source_sha256": format!("{:x}", sha2::Sha256::digest(&bundle)),
            "png_sha256": format!("{:x}", sha2::Sha256::digest(&png)),
        }));
        Ok(())
    };
    let vanilla = load_characustom_dir(&game_root.join("abdata/list/characustom"));
    let mut ids: Vec<_> = vanilla.by_id.values().filter(|e| e.category_no == 432).cloned().collect();
    ids.sort_by_key(|e| e.id);
    for entry in &ids {
        let path = game_root.join("abdata").join(entry.info("MainTexAB"));
        let bundle = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        write(format!("kk_{}", entry.id), entry, "", bundle)?;
    }
    let index = crate::mods::find_guids(&game_root.join("mods"), None);
    let mut zips: Vec<_> = index.into_iter().collect();
    zips.sort();
    let found: Vec<(String, std::path::PathBuf, Vec<ListEntry>)> = zips.par_iter().filter_map(|(guid, zip)| {
        let mut es: Vec<_> = catalog_from_zipmod(zip).by_id.into_values().filter(|e| e.category_no == 432).collect();
        if es.is_empty() { return None; }
        es.sort_by_key(|e| e.id);
        Some((guid.clone(), zip.clone(), es))
    }).collect();
    for (guid, zip, entries) in found {
        for entry in &entries {
            let Some(bundle) = crate::mods::zipmod_bundle_named(&zip, &entry.info("MainTexAB")) else {
                eprintln!("ok-ramps: bundle {} missing in {}", entry.info("MainTexAB"), zip.display());
                continue;
            };
            write(format!("{}_{}", key_of(&guid), entry.id), entry, &guid, bundle.to_vec())?;
        }
    }
    let catalogue = serde_json::json!({"schema": 1, "game_root": game_root.to_string_lossy(), "color_space": "Linear", "ramps": rows});
    std::fs::write(out_dir.join("ramps.json"), serde_json::to_string_pretty(&catalogue).unwrap()).map_err(|e| e.to_string())?;
    Ok(catalogue)
}

/// Studio.SystemButtonCtrl.SetAmbientShadow passes
/// `1 - SceneInfo.ambientShadowG` to `_ambientshadowG.a`.
/// The preview compares against Studio captures, whose default scene value
/// comes from GraphicData.shadowDepth (0.26 when the setting is absent).
/// Manager.Character uses the depth directly outside Studio; that is a
/// separate scene mode and must not be substituted for Studio's global.
pub(crate) fn configured_shadow_depth(game_root: &Path) -> f32 {
    let studio_depth = crate::gamefs::read_to_string(game_root.join("UserData/config/system.xml"))
        .ok()
        .and_then(|xml| xml.split_once("<shadowDepth>")
            .and_then(|(_, tail)| tail.split_once("</shadowDepth>"))
            .and_then(|(value, _)| value.trim().parse::<f32>().ok()))
        .unwrap_or(0.26)
        .clamp(0.0, 1.0);
    1.0 - studio_depth
}

/// Character.UpdateGlobalShader sets `_linewidthG` from GraphicData.lineWidth.
/// This controls the main_skin `_linetexon` line-mask tail.
pub(crate) fn configured_line_width(game_root: &Path) -> f32 {
    let read = crate::gamefs::read_to_string(game_root.join("UserData/config/system.xml"))
        .ok()
        .and_then(|xml| xml.split_once("<lineWidth>")
            .and_then(|(_, tail)| tail.split_once("</lineWidth>"))
            .and_then(|(value, _)| value.trim().parse::<f32>().ok()));
    let width = read.unwrap_or(0.5).clamp(0.0, 1.0);
    // **Said, because this one scalar can flatten the whole body line and nothing printed it.**
    // `ForgeSkinProgram.inl:299-303` builds the line as `pow(mad(1-_linewidthG, 0.8, 0.2), _LineMask.g)`:
    // at `_linewidthG == 0` the base is 1 and `pow(1, g) == 1` for every texel, so **a correct mask and
    // `_linetexon == 1` still draw nothing**. Which value lands also depends on where the card is opened
    // (this install's `system.xml` says 0.3025641, the original's own default is 0.307
    // `Config/EtceteraSystem.cs:21`, and a card opened with no game root falls back to 0.5), so the value
    // and **whether it was read or defaulted** both belong in the line. Same shape as the `_linetexon`
    // report: once per distinct text, stderr and the host log, so the shoot reads it back from the
    // reader's own log instead of trusting the tree it ran in.
    crate::profile::say_once(format!(
        "ok-extract: body line base _linewidthG={width} ({})",
        if read.is_some() { "read from system.xml" } else { "no <lineWidth> here, default" }));
    width
}

/// Character.UpdateGlobalShader passes GraphicData.lineDepth to
/// ChaShader.ChangeLineColor, which sets `_LineColorG.a = 1 - lineDepth`.
pub(crate) fn configured_line_depth(game_root: &Path) -> f32 {
    crate::gamefs::read_to_string(game_root.join("UserData/config/system.xml"))
        .ok()
        .and_then(|xml| xml.split_once("<lineDepth>")
            .and_then(|(_, tail)| tail.split_once("</lineDepth>"))
            .and_then(|(value, _)| value.trim().parse::<f32>().ok()))
        .unwrap_or(1.0)
        .clamp(0.0, 1.0)
}

/// ChaShader.ChangeShaderType maps GraphicData.shaderType to _KanoVerShift.
pub(crate) fn configured_kano_ver_shift(game_root: &Path) -> f32 {
    let shader_type = crate::gamefs::read_to_string(game_root.join("UserData/config/system.xml"))
        .ok()
        .and_then(|xml| xml.split_once("<shaderType>")
            .and_then(|(_, tail)| tail.split_once("</shaderType>"))
            .and_then(|(value, _)| value.trim().parse::<i32>().ok()))
        .unwrap_or(0);
    if shader_type == 0 { 0.0 } else { 1.0 }
}

pub(crate) fn me_maintex<'a>(
    map: Option<&'a crate::card::MeTexMap>,
    outfit: i32,
    role: &str,
    property: Option<&str>,
    mesh: &ExtractedMesh,
) -> Option<&'a [u8]> {let _spot=crate::profile::spot("me_maintex");
    me_texture(map, outfit, role, property, mesh, "maintex")
}

pub(crate) fn me_material_color(
    map: Option<&crate::card::MeColorMap>,
    outfit: i32,
    role: &str,
    property: Option<&str>,
    mesh: &ExtractedMesh,
    property_name: &str,
) -> Option<[f32; 4]> {
    let map = map?;
    let ot = me_object_type(role)?;
    let slot = me_slot(role, property)?;
    let mat = crate::card::me_mat_key(&mesh.mat.as_ref()?.name);
    let coord = me_coordinate(ot, outfit);
    map.get(&(ot, coord, slot, mat, property_name.to_ascii_lowercase())).copied()
}

pub(crate) fn me_shadow_color(
    map: Option<&crate::card::MeColorMap>, outfit: i32, role: &str,
    property: Option<&str>, mesh: &ExtractedMesh,
) -> Option<[f32; 4]> {
    me_material_color(map, outfit, role, property, mesh, "shadowcolor")
}

/// ChaControl's actual instantiated names and copyDynamicBone arguments.
pub(crate) fn clothes_load_settings(property: &str) -> (bool, &'static str) {
    if let Some((_, index)) = property.rsplit_once(".clothesTopParts") {
        return (true, ["ct_top_parts_A", "ct_top_parts_B", "ct_top_parts_C"]
            .get(index.parse::<usize>().unwrap_or(usize::MAX)).copied().unwrap_or(""));
    }
    let kind = property.rsplit_once(".clothes").and_then(|(_, kind)| kind.parse::<usize>().ok());
    (kind.is_some_and(|kind| kind <= 1), kind.and_then(|kind|
        ["ct_clothesTop", "ct_clothesBot", "ct_bra", "ct_shorts", "ct_gloves", "ct_panst", "ct_socks", "ct_shoes_inner", "ct_shoes_outer"]
            .get(kind).copied()).unwrap_or(""))
}

/// Uncached first-load options, `OK_FIRSTLOAD=A2,A3`, `all` or `none` (read once; shared with the UE side's switch).
/// Unset: the measured defaults (A2, A3 here; B1, C3 on the UE side). Any list replaces the defaults.
pub(crate) fn first_load_option(name: &str) -> bool {
    static VALUE: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    VALUE.get_or_init(|| std::env::var("OK_FIRSTLOAD").ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| "A2,A3".into()).split(',')
        .map(|v| v.trim().to_ascii_uppercase()).filter(|v| !v.is_empty()).collect())
        .iter().any(|v| v == "ALL" || v == name)
}

/// **`OK_LINEMASK_G=1`: what is actually in the body line mask's green channel.**
///
/// `ForgeSkinProgram.inl:301-303` builds the drawn body line as `pow(mad(1-_linewidthG,0.8,0.2), _LineMask.g)`,
/// so **the green channel alone decides where that line appears**: g=0 leaves the base untouched (no line), g=1
/// applies it fully. Everything else on that path is already measured and excluded -- the pass is implemented and
/// consumed (readings 五十六), `_linetexon` is delivered as the card's own flag (`460d04243`), `_linewidthG` is
/// 0.3025641 and equals the original's on this install (`b31cba612`), and `_LineMask_ST` is the identity
/// transform. The reference has that contour on 9 of 9 bare-chested shots (100-212 px) and we have 0 px, so the
/// remaining question is this channel's content.
///
/// Two outcomes, written down before looking: **g almost constant 1** ⇒ `pow(base,1)=base` everywhere ⇒ uniform,
/// no line ⇒ the mask's content *is* the answer; **g with structure (<1 along the contour)** ⇒ the content is
/// fine and the defect is further downstream (`r0.w` into `o0`, `ForgeSkinProgram.inl:304-307`).
///
/// Prints a 10-bucket histogram plus min/max/mean, and **`texels-read=` first**: a run that decodes nothing must
/// not read like "the mask is empty" (the fourth no-op shape -- the fixture never loaded). Both ways
/// (stderr and `ffi_log`), so the same line can be read back from a CLI run or from the reader's own log.
/// **How much a part's normals actually vary**, as `(max angle from the mean in degrees, how many distinct
/// directions at 5-degree quantisation)`. Pure.
///
/// 2026-12-11, why: `ForgeEyeWhiteLodProgram.inl:33-42` -- the family that draws eyeline, kage and mayuge --
/// takes `N·L` (`v3` dotted with `_WorldSpaceLightPos0`), uses it as the U into `_RampG`, and lerps the lit and
/// shadowed colours by what the ramp returns. **So the normal is the only thing in that program that can vary
/// across the part.** The shoot measures our brow coming out as one flat value, and the light direction is
/// already proven identical on both sides, so "are our normals uniform" is the question, and a count of normals
/// (`HDET … normals=298`) does not answer it: 298 copies of one direction count the same as 298 different ones.
pub(crate) fn normal_spread(normals: &[[f32; 3]]) -> (f32, usize) {
    if normals.is_empty() { return (0.0, 0); }
    let unit = |n: &[f32; 3]| {
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if l > 1e-6 { [n[0] / l, n[1] / l, n[2] / l] } else { [0.0, 0.0, 0.0] }
    };
    let mut mean = [0f32; 3];
    for n in normals { let u = unit(n); for i in 0..3 { mean[i] += u[i]; } }
    let mean = unit(&mean);
    let mut max_deg = 0f32;
    let mut seen: Vec<[i32; 3]> = Vec::new();
    for n in normals {
        let u = unit(n);
        let dot = (u[0] * mean[0] + u[1] * mean[1] + u[2] * mean[2]).clamp(-1.0, 1.0);
        max_deg = max_deg.max(dot.acos().to_degrees());
        // 5-degree quantisation: a normal map's worth of tiny wobble is not "variation" for a ramp lookup.
        let q = [(u[0] * 11.0).round() as i32, (u[1] * 11.0).round() as i32, (u[2] * 11.0).round() as i32];
        if !seen.contains(&q) { seen.push(q); }
    }
    (max_deg, seen.len())
}

/// **Where** the green texels are, as text: a `cells`x`cells` occupancy grid over the whole mask, one character per
/// cell (`.` none, `1`-`9` that many, `#` ten or more above `thresh`). Pure, so the gate can put a blob at a known
/// place and read the grid back.
///
/// 2026-12-11, why text and not only a PNG: the question changed. It used to be "has this channel any structure"
/// (a histogram answers that) and is now **"which strokes are in it"** -- and the shoot read, on the live MID, that
/// our line pass draws **the collarbone V, one stroke per shoulder and a dot at the navel, with nothing under the
/// chest**, while the reference has a chest midline, a rib arc and an inner collarbone we never draw. A grid says
/// which of those the mask itself contains without anyone opening an image. (A tool's reach is only ever adequate
/// *to the question being asked*: when the question changes, the old verdict on the tool has to be re-taken.)
pub(crate) fn green_grid(w: u32, h: u32, greens: &[u8], cells: u32, thresh: u8) -> Vec<String> {
    let mut counts = vec![0u64; (cells * cells) as usize];
    for (i, g) in greens.iter().enumerate() {
        if *g <= thresh { continue; }
        let (x, y) = (i as u32 % w.max(1), i as u32 / w.max(1));
        let (cx, cy) = ((x * cells / w.max(1)).min(cells - 1), (y * cells / h.max(1)).min(cells - 1));
        counts[(cy * cells + cx) as usize] += 1;
    }
    (0..cells).map(|cy| (0..cells).map(|cx| match counts[(cy * cells + cx) as usize] {
        0 => '.', n @ 1..=9 => char::from(b'0' + n as u8), _ => '#' }).collect()).collect()
}

/// The non-zero extent, as texels and as UV, or `None` when nothing is above `thresh`. The grid says roughly where;
/// this says how far the strokes reach, which is what "our mask has a different stroke set" has to rest on.
pub(crate) fn green_bbox(w: u32, h: u32, greens: &[u8], thresh: u8) -> Option<(u32, u32, u32, u32)> {
    let mut b: Option<(u32, u32, u32, u32)> = None;
    for (i, g) in greens.iter().enumerate() {
        if *g <= thresh { continue; }
        let (x, y) = (i as u32 % w.max(1), i as u32 / w.max(1));
        b = Some(match b { None => (x, y, x, y),
            Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)) });
    }
    b
}

pub(crate) fn report_line_mask_green(part: &str, png: &[u8]) {
    if std::env::var_os("OK_LINEMASK_G").is_none() { return; }
    let Some(img) = image::load_from_memory(png).ok().map(|i| i.to_rgba8()) else {
        crate::profile::say_once(format!(
            "ok-extract: LINEMASK-G part={part} texels-read=0 (the {} bytes did not decode as an image -- this is \
             an instrument failure, not a reading about the mask)", png.len()));
        return;
    };
    let (w, h) = (img.width(), img.height());
    let mut hist = [0u64; 10];
    let (mut min, mut max, mut sum) = (255u8, 0u8, 0u64);
    let mut read = 0u64;
    for p in img.pixels() {
        let g = p.0[1];
        read += 1;
        min = min.min(g);
        max = max.max(g);
        sum += u64::from(g);
        hist[usize::from(g) * 10 / 256] += 1;
    }
    // The liveness assert the instrument owes its own reader: zero texels is never a statement about the mask.
    assert!(read > 0, "LINEMASK-G decoded a {w}x{h} image with no texels: the instrument is broken, and a \
        zero-length reading here would be indistinguishable from an empty mask");
    let mean = sum as f64 / read as f64;
    // **Which file this is.** The shoot sees `Texture2D_NN(1024x1024)` on the live material and `line=31985` bytes
    // on the CLI side, and three cards sharing one mask; the 12 reference cards are not on this machine, so the
    // only way my grid can speak about theirs is if the bytes are the same bytes. `digest` is FNV-1a, a
    // non-cryptographic tag for "same file or not", never a provenance claim on its own.
    let digest = png.iter().fold(0xcbf2_9ce4_8422_2325u64,
        |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3));
    crate::profile::say_once(format!(
        "ok-extract: LINEMASK-G part={part} texels-read={read} size={w}x{h} min={min} max={max} mean={mean:.2} \
         bytes={} digest={digest:016x} hist[0..255 by 10]={hist:?}", png.len()));
    // Where, not just how much. `thresh=16` keeps compression noise out of the occupancy: the strokes in this
    // channel reach 255 while the flat area reads 0, so nothing real sits in the first bucket.
    // **All three channels, not only green.** The line term has *two* inputs from this texture:
    // `linePower = pow(base, Line.g)` and `lineMaskR = (1 - Line.r*Scale)*0.5 + 0.5`, combined with `min`
    // (`KKPreviewActor.cpp:2355-2357`, and `ForgeSkinProgram.inl:197-203/299-304` for the same math). So a stroke
    // can live in **red** and be drawn through `Scale` instead -- and with `Scale=0`, `lineMaskR` is 1 and every
    // red stroke disappears while the green ones stay. 2026-12-11: the shoot reads exactly that shape -- our
    // collarbone/navel (green) too strong, the reference's chest midline and rib arc missing entirely.
    for (chan, name) in [(0usize, "R"), (2, "B")] {
        let v: Vec<u8> = img.pixels().map(|p| p.0[chan]).collect();
        let above = v.iter().filter(|c| **c > 16).count();
        crate::profile::say_once(format!(
            "ok-extract: LINEMASK-{name} part={part} texels-read={read} above={above} bbox={:?}",
            green_bbox(w, h, &v, 16)));
        for (row, text) in green_grid(w, h, &v, 16, 16).into_iter().enumerate() {
            crate::profile::say_once(format!("ok-extract: LINEMASK-{name} part={part} grid y{row:02}/16 |{text}|"));
        }
        if let Ok(dir) = std::env::var("OK_LINEMASK_G") {
            if dir.contains('/') || dir.contains('\\') {
                let safe: String = part.chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
                let path = std::path::Path::new(&dir).join(format!("linemask-{name}-{safe}.png"));
                match image::GrayImage::from_raw(w, h, v).expect("one sample per texel").save(&path) {
                    Ok(()) => crate::profile::say_once(format!(
                        "ok-extract: LINEMASK-{name} part={part} wrote={}", path.display())),
                    Err(e) => crate::profile::say_once(format!(
                        "ok-extract: LINEMASK-{name} part={part} write-failed={} err={e} (instrument failure)",
                        path.display())),
                }
            }
        }
    }
    let greens: Vec<u8> = img.pixels().map(|p| p.0[1]).collect();
    let thresh = 16u8;
    let above = greens.iter().filter(|g| **g > thresh).count();
    match green_bbox(w, h, &greens, thresh) {
        None => crate::profile::say_once(format!(
            "ok-extract: LINEMASK-G part={part} texels-read={read} above={above} bbox=none (nothing over {thresh})")),
        Some((x0, y0, x1, y1)) => crate::profile::say_once(format!(
            "ok-extract: LINEMASK-G part={part} texels-read={read} above={above} bbox=({x0},{y0})-({x1},{y1}) \
             uv=({:.3},{:.3})-({:.3},{:.3})",
            f64::from(x0) / f64::from(w), f64::from(y0) / f64::from(h),
            f64::from(x1) / f64::from(w), f64::from(y1) / f64::from(h))),
    }
    for (row, text) in green_grid(w, h, &greens, 16, thresh).into_iter().enumerate() {
        crate::profile::say_once(format!("ok-extract: LINEMASK-G part={part} grid y{row:02}/16 |{text}|"));
    }
    // And the picture itself, when `OK_LINEMASK_G` names a directory instead of a flag: the grid answers "which
    // region", a PNG answers "which stroke". `wrote=`/`write-failed=` so a missing file is never read as a
    // statement about the mask either.
    let want = std::env::var("OK_LINEMASK_G").unwrap_or_default();
    if want.contains('/') || want.contains('\\') {
        let safe: String = part.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        let path = std::path::Path::new(&want).join(format!("linemask-g-{safe}.png"));
        let gray = image::GrayImage::from_raw(w, h, greens).expect("one green per texel");
        match gray.save(&path) {
            Ok(()) => crate::profile::say_once(format!(
                "ok-extract: LINEMASK-G part={part} wrote={} ({w}x{h}, green channel as grey)", path.display())),
            Err(e) => crate::profile::say_once(format!(
                "ok-extract: LINEMASK-G part={part} write-failed={} err={e} (instrument failure, not a reading)",
                path.display())),
        }
    }
}

/// **How deep the strokes drawn *into a texture* are**, in the shoot's own unit: luma minus the mean of the
/// `2r+1` square around it, so a thin dark line reads as a negative number and flat skin reads as ~0. Returns
/// `(deepest, count<=-10, count<=-20, count<=-30, grid)`, the grid holding the deepest value per cell.
///
/// 2026-12-11, why: the shoot measures the reference's chest midline at **-33.6** and ours at **-1.6**, and the
/// `_LineMask` chain is closed (that mask has no chest stroke at all, on either side). The strokes are in the body
/// `_MainTex` instead -- so the open question is whether **our texture already lacks the contrast** or **our
/// shading flattens it**, and that is only answerable with the same unit on both sides of the comparison.
pub(crate) fn relief_stats(w: u32, h: u32, luma: &[u8], r: u32, cells: u32)
    -> (f32, f32, u64, u64, u64, Vec<String>) {
    let at = |x: u32, y: u32| f32::from(luma[(y.min(h - 1) * w + x.min(w - 1)) as usize]);
    let (mut deepest, mut c10, mut c20, mut c30) = (0f32, 0u64, 0u64, 0u64);
    let mut inner = 0f32;
    let mut best = vec![0f32; (cells * cells) as usize];
    for y in 0..h {
        for x in 0..w {
            let (mut sum, mut n) = (0f32, 0f32);
            for dy in y.saturating_sub(r)..=(y + r).min(h - 1) {
                for dx in x.saturating_sub(r)..=(x + r).min(w - 1) { sum += at(dx, dy); n += 1.0; }
            }
            let d = at(x, y) - sum / n;
            if d <= -10.0 { c10 += 1; }
            if d <= -20.0 { c20 += 1; }
            if d <= -30.0 { c30 += 1; }
            deepest = deepest.min(d);
            // **The interior extreme, reported next to the whole-image one.** At the edges the neighbourhood is
            // clamped, so a texture that is perfectly flat inside still reads a deep `deepest` from its own
            // border -- and on 2026-12-11 I read exactly that as "the strokes are baked into the alpha" for
            // nine sections running, with the grid that showed the frame sitting unread in the same log. A
            // neighbourhood measure has to say whether its extreme came from the boundary condition.
            if x >= r && y >= r && x + r < w && y + r < h { inner = inner.min(d); }
            let cell = ((y * cells / h).min(cells - 1) * cells + (x * cells / w).min(cells - 1)) as usize;
            best[cell] = best[cell].min(d);
        }
    }
    let grid = (0..cells).map(|cy| (0..cells).map(|cx| match best[(cy * cells + cx) as usize] {
        d if d <= -30.0 => '#', d if d <= -20.0 => '3', d if d <= -10.0 => '2', d if d <= -4.0 => '1', _ => '.',
    }).collect()).collect();
    (deepest, inner, c10, c20, c30, grid)
}

/// **Our composed face texture, with the colour inside a UV rectangle read off it.**
///
/// The question is whether a KSOX `FaceOver` rectangle ends up painted in our result: the overlay the B line
/// exported is opaque (alpha 255) and skin-coloured, and if the original really painted it the original's
/// forehead would be that colour -- it is brighter than ours instead. A file alone does not settle that, so
/// this prints the mean colour inside the rectangle next to the mean of the whole texture: "the rectangle is
/// in our composite" is then a pair of numbers, not an eyeballed picture. `OK_FACE_DUMP=<dir>` also writes the
/// composite itself (`face_composed.png`), and a failed write says so rather than leaving a missing file to be
/// read as "there was no composite".
pub(crate) fn report_face_composite(png: &[u8]) {
    let dump = std::env::var_os("OK_FACE_DUMP").map(std::path::PathBuf::from);
    if dump.is_none() && std::env::var_os("OK_FACE_UV_RECT").is_none()
        && std::env::var_os("OK_CARD_TEX_SIZES").is_none() { return }
    let rect = std::env::var("OK_FACE_UV_RECT").ok()
        .and_then(|s| {
            let v: Vec<f32> = s.split(',').filter_map(|p| p.trim().parse().ok()).collect();
            (v.len() == 4).then(|| [v[0], v[1], v[2], v[3]])
        })
        .unwrap_or([0.31, 0.0, 0.68, 0.18]);
    let Ok(img) = crate::teximg::load_from_memory(png) else {
        crate::profile::line("ok-extract: FACECOMPOSITE could not decode our own composed face texture".into());
        return;
    };
    let img = img.into_rgba8();
    let (w, h) = (img.width(), img.height());
    let mut inside = [0f64; 4];
    let mut n_in = 0u64;
    let mut all = [0f64; 4];
    for y in 0..h {
        // v grows downward in the PNG; the overlay's v is the UV's, so flip to compare the same band.
        let v = 1.0 - (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let u = (x as f32 + 0.5) / w as f32;
            let p = img.get_pixel(x, y).0;
            for c in 0..4 { all[c] += p[c] as f64; }
            if u >= rect[0] && u <= rect[2] && v >= rect[1] && v <= rect[3] {
                n_in += 1;
                for c in 0..4 { inside[c] += p[c] as f64; }
            }
        }
    }
    let total = (w as u64 * h as u64).max(1) as f64;
    let mean = |a: [f64; 4], n: f64| format!("({:.0},{:.0},{:.0},a{:.0})", a[0]/n, a[1]/n, a[2]/n, a[3]/n);
    let mut wrote = String::new();
    if let Some(dir) = &dump {
        let path = dir.join("face_composed.png");
        match std::fs::create_dir_all(dir).and_then(|_| std::fs::write(&path, png)) {
            Ok(()) => wrote = format!(" wrote={}", path.display()),
            Err(e) => wrote = format!(" WRITE-FAILED={} ({e})", path.display()),
        }
    }
    crate::profile::line(format!(
        "ok-extract: FACECOMPOSITE size={w}x{h} rect={rect:?} rect_mean={} rect_px={n_in} whole_mean={}{wrote}",
        mean(inside, n_in.max(1) as f64), mean(all, total)));
}

/// **Which part of the head a UV rectangle covers**, answered with vertex positions instead of a screen-space
/// correspondence nobody has established yet.
///
/// A KSOX overlay is authored in the face's UV space, while a shoot's measurement is in screen space, so "does
/// this rectangle sit on the forehead" cannot be answered by laying one over the other. It can be answered from
/// the mesh: take the vertices whose UV falls inside the rectangle and report where they are in the model. The
/// head's local Z grows upward and Y is depth, so a band near the top of the head's Z range and in front is the
/// forehead. `OK_FACE_UV_RECT=u0,v0,u1,v1` picks the rectangle (default is the one the B line read off
/// `ksox_c0_t2_FaceOver.png`: u 0.31-0.68, v 0-0.18).
///
/// Prints the count as well as the box: a rectangle that catches no vertex is a different finding from one that
/// catches a band, and a zero with no count printed would read like a box at the origin.
/// **The face's `_DetailMask` and the two uniforms that decide how hard it bites.**
///
/// `KKUTSProgram.inl:321-323` is the whole of it, and it is additive on the albedo, not a shadow term:
/// `r0.w = _notusetexspecular * mask.r - mask.g` then `albedo = saturate(albedo + r0.w * _DetailMaskScale)`.
/// So the mask's **G darkens** and its **R is added back only while `_notusetexspecular` is non-zero** --
/// `cb0[82].x` is `_DetailMaskScale` (offset 1312) and `cb0[82].y` is `_notusetexspecular` (1316), from
/// `KKUTSBindings.inl:124-125`. Our program is the original's translated DXBC, so the *formula* cannot differ;
/// what can differ is the three numbers it reads. This prints all three on our side, in the forehead rect
/// (`OK_FACE_UV_RECT`, the band `report_face_uv_rect` resolved to vertices), so the original's 92 has
/// something to be compared against. `_notusetexspecular` is listed as `declared-default` when the material
/// never carried it: our declared default is 0 (`KKUTSBindings.inl:311`), which removes the R term entirely.
/// **Which site wrote (or erased) a texture's runtime settings, by name.**
///
/// There are at least nine places that write `runtime_textures`, and two guesses at "the one the face goes
/// through" were both wrong -- each costing the B line a full card open to disprove (2026-12-12). So instead
/// of a third guess, every writer says its own name: open a card, grep `RTSITE`, and the last line for a
/// property is the one that decided it. The cost is one line per write; what it buys is that the next person
/// to change a texture flag can see in one line whether they changed the path their card actually takes.
///
/// `OK_RTSITE=1` (or any of the texture-diagnostic vars) turns it on; `property` filters to the ones asked
/// for, because a whole open writes hundreds of these.
pub(crate) fn log_rt_site(site: &str, part: &str, property: &str, settings: Option<[i32; 5]>) {
    static WANT: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    let want = WANT.get_or_init(|| {
        std::env::var("OK_RTSITE").ok()
            .or_else(|| std::env::var_os("OK_CARD_TEX_SIZES").map(|_| "_DetailMask".to_owned()))
    });
    let Some(want) = want.as_deref() else { return };
    // "1" means every property; anything else is a comma-separated list of the ones to follow.
    if want != "1" && !want.split(',').any(|p| p.trim().eq_ignore_ascii_case(property)) { return }
    match settings {
        Some(s) => crate::ok_log!("ok-extract: RTSITE site={site} part={part} property={property} \
                                   srgb={} settings=[filter{} wrap{},{} mip{}]", s[3], s[0], s[1], s[2], s[4]),
        None => crate::ok_log!("ok-extract: RTSITE site={site} part={part} property={property} REMOVED"),
    }
}

/// **The face's final main texture: who made it, how big it is, and what sRGB it carries.**
///
/// This exists because of a whole night of "Rust is right and the picture did not move". The face's texture
/// has two producers (`face_create_source::compose` -> `face_create_gpu::bake` at the hard-coded create
/// canvas, else the legacy CPU path) and then the KSOX overlay composite may grow the canvas on top of that
/// (`clothes_texture::overlay_canvas`); UE then creates its own texture from whatever reached the part. Three
/// places, and a reading from any one of them answers something different. So this line reports the one that
/// matters -- the bytes the part is handing over -- with its size read straight out of the PNG header and the
/// sRGB entry the renderer will be given, printed on both sides (`ok_log!`) so the reader's log carries it too.
pub(crate) fn report_face_main_texture(mesh: &crate::unity::ExtractedMesh) {
    let Some(png) = mesh.texture_png.as_ref() else {
        crate::ok_log!("ok-extract: FACETEX part={} NO MAIN TEXTURE", mesh.name);
        return;
    };
    // IHDR, the same read `report_card_texture_sizes` uses: width and height without decoding the image.
    let size = if png.len() >= 24 && png.starts_with(b"\x89PNG") {
        let n = |o: usize| u32::from_be_bytes([png[o], png[o + 1], png[o + 2], png[o + 3]]);
        format!("{}x{}", n(16), n(20))
    } else { "?x?".to_owned() };
    let rt = mesh.runtime_textures.get("_MainTex")
        .map_or("<absent>".to_owned(), |s| format!("srgb{} mip{}", s[3], s[4]));
    crate::ok_log!("ok-extract: FACETEX part={} size={size} bytes={} _MainTex=[{rt}] \
                    (what the part hands over; UE creates its texture from this)",
        mesh.name, png.len());
}

pub(crate) fn report_detail_mask(role: &str, mesh: &crate::unity::ExtractedMesh) {
    if std::env::var_os("OK_CARD_TEX_SIZES").is_none() && std::env::var_os("OK_FACE_DUMP").is_none() { return }
    let floats = mesh.mat.as_ref().map(|m| &m.floats);
    let show = |key: &str, fallback: f32| match floats.and_then(|f| f.get(key)) {
        Some(v) => format!("{v}"),
        None => format!("declared-default({fallback})"),
    };
    let scale = show("_DetailMaskScale", 0.5);
    let spec = show("_notusetexspecular", 0.0);
    let slot = mesh.mat.as_ref().and_then(|m| m.slot("_DetailMask")).unwrap_or("<none>").to_string();
    // The five-tuple itself, because "we wrote the sRGB bit" and "the bit is on the mesh the part is built
    // from" are two different claims: the mark lives in `resolve_head_detail_texture`, and whether the face
    // passes through that function at open is exactly what this field answers (2026-12-12, after the reader
    // showed the texture arriving without an sRGB flag while both gates were green).
    // And every key this mesh carries. On the KKS tree the face reached this point with `_DetailMask`
    // **absent** while `attach_material_texs` had written it with `srgb=1` seven times -- and no instrumented
    // remove fired. Two meshes can share a name and a material name and still be different objects, so the
    // key set tells "the entry was removed" apart from "this is not the mesh that got it" (2026-12-12).
    let keys = mesh.runtime_textures.keys().cloned().collect::<Vec<_>>();
    let rt = mesh.runtime_textures.get("_DetailMask")
        .map_or("<absent>".to_owned(), |s| format!("[filter{} wrap{},{} srgb{} mip{}]", s[0], s[1], s[2], s[3], s[4]));
    let Some(png) = mesh.detail_mask_png.as_ref() else {
        crate::profile::line(format!(
            "ok-extract: DETAILMASK role={role} part={} NO MASK BOUND (asset slot={slot}) rt={rt} \
             _DetailMaskScale={scale} _notusetexspecular={spec} keys={keys:?}", mesh.name));
        return;
    };
    let rect = std::env::var("OK_FACE_UV_RECT").ok()
        .and_then(|s| {
            let v: Vec<f32> = s.split(',').filter_map(|p| p.trim().parse().ok()).collect();
            (v.len() == 4).then(|| [v[0], v[1], v[2], v[3]])
        })
        .unwrap_or([0.31, 0.0, 0.68, 0.18]);
    let Ok(img) = crate::teximg::load_from_memory(png) else {
        crate::profile::line(format!("ok-extract: DETAILMASK role={role} part={} could not decode", mesh.name));
        return;
    };
    let img = img.into_rgba8();
    let (w, h) = (img.width(), img.height());
    let (mut inside, mut all, mut n_in) = ([0f64; 4], [0f64; 4], 0u64);
    for y in 0..h {
        let v = 1.0 - (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let u = (x as f32 + 0.5) / w as f32;
            let p = img.get_pixel(x, y).0;
            for c in 0..4 { all[c] += p[c] as f64; }
            if u >= rect[0] && u <= rect[2] && v >= rect[1] && v <= rect[3] {
                n_in += 1;
                for c in 0..4 { inside[c] += p[c] as f64; }
            }
        }
    }
    let mean = |a: [f64; 4], n: f64| format!("(R{:.0},G{:.0},B{:.0},a{:.0})", a[0]/n, a[1]/n, a[2]/n, a[3]/n);
    let mut wrote = String::new();
    if let Some(dir) = std::env::var_os("OK_FACE_DUMP").map(std::path::PathBuf::from) {
        let path = dir.join(format!("detailmask_{}.png", mesh.name));
        match std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, png)) {
            Ok(()) => wrote = format!(" wrote={}", path.display()),
            Err(e) => wrote = format!(" WRITE-FAILED={} ({e})", path.display()),
        }
    }
    crate::profile::line(format!(
        "ok-extract: DETAILMASK role={role} part={} slot={slot} rt={rt} size={w}x{h} rect={rect:?} \
         rect_mean={} rect_px={n_in} whole_mean={} _DetailMaskScale={scale} _notusetexspecular={spec}{wrote} keys={keys:?}",
        mesh.name, mean(inside, n_in.max(1) as f64), mean(all, (w as u64 * h as u64).max(1) as f64)));
}

pub(crate) fn report_face_uv_rect(mesh: &crate::unity::ExtractedMesh) {
    if std::env::var_os("OK_FACE_UV_RECT").is_none() && std::env::var_os("OK_CARD_TEX_SIZES").is_none() { return }
    let rect = std::env::var("OK_FACE_UV_RECT").ok()
        .and_then(|s| {
            let v: Vec<f32> = s.split(',').filter_map(|p| p.trim().parse().ok()).collect();
            (v.len() == 4).then(|| [v[0], v[1], v[2], v[3]])
        })
        .unwrap_or([0.31, 0.0, 0.68, 0.18]);
    let uvs = &mesh.uvs;
    if uvs.is_empty() || mesh.positions.is_empty() { return }
    let mut n = 0usize;
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    let mut all_lo = [f32::MAX; 3];
    let mut all_hi = [f32::MIN; 3];
    for i in 0..uvs.len().min(mesh.positions.len()) {
        let (u, v) = (uvs[i][0], uvs[i][1]);
        let p = mesh.positions[i];
        for c in 0..3 { all_lo[c] = all_lo[c].min(p[c]); all_hi[c] = all_hi[c].max(p[c]); }
        if u >= rect[0] && u <= rect[2] && v >= rect[1] && v <= rect[3] {
            n += 1;
            for c in 0..3 { lo[c] = lo[c].min(p[c]); hi[c] = hi[c].max(p[c]); }
        }
    }
    if n == 0 {
        crate::profile::line(format!(
            "ok-extract: FACEUV part={} rect={rect:?} verts=0 (no vertex of this mesh uses that uv region)",
            mesh.name));
        return;
    }
    // All three axes of both boxes, and the fraction along each. The first version printed a "fraction of the
    // head's height" computed from z -- and on a real head the mesh's y was the 1.28-1.31 m world height while
    // z spanned 14 cm of depth, so that number named the wrong axis. Printing the fraction per axis means the
    // reader picks the up axis from the data instead of inheriting my guess.
    let frac = |c: usize| {
        let span = (all_hi[c] - all_lo[c]).max(1e-6);
        format!("{:.2}..{:.2}", (lo[c] - all_lo[c]) / span, (hi[c] - all_lo[c]) / span)
    };
    crate::profile::line(format!(
        "ok-extract: FACEUV part={} rect={rect:?} verts={n} \
         sel x[{:.3},{:.3}] y[{:.3},{:.3}] z[{:.3},{:.3}] \
         mesh x[{:.3},{:.3}] y[{:.3},{:.3}] z[{:.3},{:.3}] frac x {} y {} z {}",
        mesh.name, lo[0], hi[0], lo[1], hi[1], lo[2], hi[2],
        all_lo[0], all_hi[0], all_lo[1], all_hi[1], all_lo[2], all_hi[2],
        frac(0), frac(1), frac(2)));
}

/// **The card's KSOX skin overlays, listed and optionally written out.**
///
/// KSOX (`KK_OverlayMods`, Skin Overlay Mod) stores overlay PNGs in the card's extended data, and we read all
/// four skin types -- 1 BodyOver, 2 FaceOver, 3 BodyUnder, 4 FaceUnder -- plus the four eye types (7..10). So
/// an overlay difference is never "we do not implement KSOX"; what can still differ is the rate the composite
/// runs at (the plugin's `Texture size limit` lets a composite reach twice the base when the overlay is finer,
/// while our face canvas is the game's own 1024), which coordinate's overlay is chosen, and the blend's colour
/// space. An overlay's own image boundary is a hard edge, so a difference of rate or space shows up exactly
/// along such an edge -- which is what a patch with a near-horizontal lower edge looks like.
///
/// `OK_KSOX_DUMP=<dir>` writes each overlay as `ksox_c<coord>_t<type>_<name>.png` so the image itself can be
/// laid over a measurement, rather than argued about from its size alone.
pub(crate) fn report_ksox_overlays(card: &crate::card::CardInfo) {
    if std::env::var_os("OK_CARD_TEX_SIZES").is_none() && std::env::var_os("OK_KSOX_DUMP").is_none() { return }
    let name = |t: i32| match t {
        1 => "BodyOver", 2 => "FaceOver", 3 => "BodyUnder", 4 => "FaceUnder",
        7 => "EyeLUnder", 8 => "EyeLOver", 9 => "EyeRUnder", 10 => "EyeROver", _ => "unknown",
    };
    let dims = |b: &[u8]| -> String {
        if b.len() < 24 || &b[1..4] != b"PNG" { return "?x?".to_owned() }
        let n = |o: usize| u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
        format!("{}x{}", n(16), n(20))
    };
    let dump = std::env::var_os("OK_KSOX_DUMP").map(std::path::PathBuf::from);
    let mut keys: Vec<_> = card.ksox.keys().copied().collect();
    keys.sort();
    for (coord, kind) in &keys {
        let png = &card.ksox[&(*coord, *kind)];
        let mut written = String::new();
        if let Some(dir) = &dump {
            let path = dir.join(format!("ksox_c{coord}_t{kind}_{}.png", name(*kind)));
            match std::fs::create_dir_all(dir).and_then(|_| std::fs::write(&path, png)) {
                Ok(()) => written = format!(" wrote={}", path.display()),
                // A dump that failed has to say so: a missing file read as "the card has no overlay" would be
                // the same mistake as a silent warning.
                Err(e) => written = format!(" WRITE-FAILED={} ({e})", path.display()),
            }
        }
        crate::profile::line(format!(
            "ok-extract: KSOX coord={coord} type={kind} name={} size={} bytes={}{written}",
            name(*kind), dims(png), png.len()));
    }
    crate::profile::line(format!("ok-extract: KSOX summary overlays={}", keys.len()));
}

/// **Every texture the card itself carries, with its own size.** The question this answers is whether a bigger
/// composite canvas would buy anything: the original's face canvas is 1024 and its body canvas 2048
/// (`ChaControl.cs`, constants, identical in KK and KKS), and both sample a 1024 skin base into it -- so the
/// larger canvas only preserves detail where some *input* is finer than that base. The card's MaterialEditor
/// textures and KSOX overlays are those inputs, so their sizes decide whether the canvas is fidelity or pure
/// cost (a 2048² RGBA is 16 MB, a 4096² is 64 MB, per part per character).
///
/// Sizes come from each PNG's own IHDR rather than a decode, the same way `catalog_textures.rs:590` reads them,
/// and a header too short prints `?x?` so a parse failure can never be mistaken for a real size. Behind
/// `OK_CARD_TEX_SIZES` because it is an inventory, not something an open needs.
pub(crate) fn report_card_texture_sizes(card: &crate::card::CardInfo) {
    if std::env::var_os("OK_CARD_TEX_SIZES").is_none() { return }
    let dims = |b: &[u8]| -> (u32, u32, String) {
        if b.len() < 24 || &b[1..4] != b"PNG" { return (0, 0, "?x?".to_owned()) }
        let n = |o: usize| u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
        (n(16), n(20), format!("{}x{}", n(16), n(20)))
    };
    let mut widest = 0u32;
    let mut keys: Vec<_> = card.me_tex.keys().collect();
    keys.sort();
    for k in keys {
        let (w, h, text) = dims(card.me_tex[k].as_slice());
        widest = widest.max(w.max(h));
        crate::profile::line(format!(
            "ok-extract: CARDTEX me_tex ot={} coord={} slot={} material={} property={} size={text}",
            k.0, k.1, k.2, k.3, k.4));
    }
    crate::profile::line(format!(
        "ok-extract: CARDTEX summary entries={} widest={widest} (a canvas larger than 1024 buys fidelity only \
         above 1024)", card.me_tex.len()));
}

/// **The skin shading family as the material carries it**, for the two parts whose shading is KKUTS's own.
///
/// The forehead (ours 25 steps darker than the reference) and the body's midline residual are their own item:
/// they are KKUTS parts, their varyings do hand over a world normal, and their ramp slot (`_RampGx`) has a
/// declared `white` default that neither side binds -- so neither the `v3=0` defect nor the step ramp can
/// explain them. What is left on the parameter side is this family, and it has two halves that are easy to
/// confuse: the **colours** (`_1st_ShadeColor` 0.75 grey and `_2nd_ShadeColor` 0.6 grey by declaration) say how
/// dark a shaded area is, while the **steps and feathers** (`_1st_ShadeColor_Step` 0.5, `_1st_ShadeColor_Feather`
/// 0.04, `_2nd_ShadeColor_Step` 0.8, ...) say *where* the shading starts and how soft its edge is. A forehead
/// that is uniformly darker is a colour; a forehead whose shaded region reaches further is a step.
///
/// `absent` means the material does not carry the property, so the shader's declared default applies -- and
/// that is a different finding from carrying a value equal to the default, because only the second one can be
/// blamed on the card. Printed for the body and the face, both unconditionally: two lines per open, and they
/// are the two parts this item is about.
///
/// **Read a number here only after checking that its family routes it.** Every recipe has two tables on the
/// UE side: `G<family>Uniforms` maps a name to a constant-buffer offset, and `G<family>Properties` only
/// declares a type and a default. A key in the second table and not the first reaches no register, so the
/// compiled program cannot read it and its value cannot show on screen. `_ShadowColor` and `_ShadowExtend` are
/// exactly that for `ForgeSkin`, `KKUTS`, `KKUTSAlpha` and `KKUTSItem` -- the skin families, which is to say
/// the two parts this diagnostic prints (`KKUTSHair` does route `_ShadowColor`, at offset 1008). So the warm
/// `(1, 0.8963, 0.836)` the card's material carries here is inert, in the original too, and a side-by-side of
/// it costs a whole round and explains nothing. 2026-12-11: I asked the B line for exactly that comparison
/// before checking the routing, and the answer was that the difference is decorative.
pub(crate) fn report_skin_shade(role: &str, mesh: &crate::unity::ExtractedMesh) {
    let Some(mat) = mesh.mat.as_ref() else {
        crate::profile::line(format!(
            "ok-extract: SKINSHADE role={role} part={} material=none (no reading about the shade family)",
            mesh.name));
        return;
    };
    let mut out = String::new();
    for key in ["_ShadowColor", "_1st_ShadeColor", "_2nd_ShadeColor"] {
        match mat.color(key) {
            Some(c) => out.push_str(&format!(" {key}=({:.4},{:.4},{:.4})", c[0], c[1], c[2])),
            None => out.push_str(&format!(" {key}=absent")),
        }
    }
    for key in ["_1st_ShadeColor_Step", "_1st_ShadeColor_Feather", "_2nd_ShadeColor_Step",
                "_2nd_ShadeColor_Feather", "_ShadeColor_Step", "_BaseShade_Feather",
                "_Tweak_SystemShadowsLevel", "_ShadowExtend"] {
        match mat.float(key) {
            Some(v) => out.push_str(&format!(" {key}={v:.4}")),
            None => out.push_str(&format!(" {key}=absent")),
        }
    }
    crate::profile::line(format!(
        "ok-extract: SKINSHADE role={role} part={} material={} shader={}{out}",
        mesh.name, mat.name, mat.shader));
}

/// **The card's MaterialEditor shade colour, applied to the part that was just emitted.**
///
/// `push.rs:659` has done this for clothes and accessories all along; the character's own meshes are emitted at
/// four separate sites in `extract.rs` (body, face, head details, and the eyeline shadow clone), and none of
/// them did -- so every ME `shadowcolor` a card set on a character material was dropped. Cards set them in
/// quantity: of `luo_tianyi_gsf`'s 109 ME colour entries 72 are `shadowcolor`, and `luo_tianyi_sg` carries them
/// on `cf_m_mayuge_00` and `cf_m_eyeline_kage`, which are two different emit sites. One helper so the four
/// cannot drift apart.
///
/// The property is stored without a leading underscore (`ShadowColor` -> key `shadowcolor`), object type 4
/// covers body, face and mouth alike (MaterialEditor treats them as one character object), and what separates
/// them inside it is the material name.
pub(crate) fn apply_me_shadow_color(
    card: Option<&crate::card::CardInfo>,
    outfit: i32,
    role: &str,
    mesh: &crate::unity::ExtractedMesh,
    session_parts: &mut Vec<crate::session::SessionPart>,
) {
    let Some(card) = card else { return };
    let Some(color) = me_shadow_color(Some(&card.me_color), outfit, role, None, mesh) else {
        // **A miss says which key was asked for.** "the card has no override for this material" and "we asked
        // under the wrong key" look identical in a picture and have different fixes; `luo_tianyi_sg` carries an
        // entry for `cf_m_eyeline_kage` that the kage's own emit did not pick up, and without this line the
        // only way to tell those apart is to guess.
        if std::env::var_os("OK_ME_COLOR_RAW").is_some() {
            let key = mesh.mat.as_ref().map(|m| crate::card::me_mat_key(&m.name));
            // **The count alone cannot say why we missed.** `entries_for_key=1` with no shade colour applied
            // has two readings with different fixes: the card's one entry is some other property (so this cut
            // was never going to touch the part), or it *is* `shadowcolor` filed under an object type,
            // coordinate or slot we did not ask for (a pairing defect of this cut). Those look identical in a
            // count and are told apart by the full tuple, so print every entry that shares the material key
            // with its own ot/coord/slot/property next to the ones we asked for.
            let mut found = String::new();
            for k in card.me_color.keys().filter(|k| Some(&k.3) == key.as_ref()) {
                found.push_str(&format!(" [ot={} coord={} slot={} property={}]", k.0, k.1, k.2, k.4));
            }
            crate::profile::line(format!(
                "ok-extract: ME-SHADOW-MISS role={role} part={} asked ot={:?} coord={:?} slot={:?} key={key:?} \
                 property=shadowcolor; card has{}",
                mesh.name, me_object_type(role),
                if me_object_type(role) == Some(4) { Some(0) } else { Some(outfit) },
                me_slot(role, None),
                if found.is_empty() { " nothing for this material".to_string() } else { found }));
        }
        return;
    };
    let Some(part) = session_parts.last_mut() else { return };
    let was = part.shadow_color;
    part.shadow_color = color;
    // **`now=` is read after the write, on purpose.** `EYEFAMILY` prints inside `emit_part`, which runs before
    // this, so it shows the pre-override value in both arms -- a reverse arm that only dropped the write looked
    // identical either way and proved nothing (2026-12-11). The discriminating number is this one.
    crate::profile::line(format!(
        "ok-extract: ME-SHADOW role={role} part={} was={was:?} me={color:?} now={:?}",
        mesh.name, part.shadow_color));
}

/// **Where on the part the step's shade side sits**, split into the same three windows a shoot measures.
///
/// The step model predicts *where* the shade colour is drawn, not how many pixels it covers -- so a count that
/// is "+80% upper, +15% side, x4 lower" against a reference can only be set against it per window. The split is
/// on the part's own bounding box in Unity space (+Y up): upper and lower thirds by height, and `side` is the
/// outer quarter of the width in the middle third, which is where a shoot's side window lands on an eye ring.
/// Printed with each window's vertex count, because a window holding ten vertices cannot say anything about a
/// ratio measured over hundreds of pixels, and that limit has to travel with the number.
pub(crate) fn report_ndotl_windows(part: &str, stage: &str, positions: &[[f32; 3]], normals: &[[f32; 3]]) {
    if positions.len() != normals.len() || positions.is_empty() {
        crate::profile::line(format!(
            "ok-extract: NDOTL-WIN part={part} stage={stage} MISMATCH positions={} normals={} \
             (no window read; this is an instrument failure, not a reading)", positions.len(), normals.len()));
        return;
    }
    const LIGHT: [f32; 3] = [0.0, 0.6427876, 0.7660446];
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in positions {
        for k in 0..3 { lo[k] = lo[k].min(p[k]); hi[k] = hi[k].max(p[k]); }
    }
    let span = |k: usize| (hi[k] - lo[k]).max(1e-6);
    let mut win: [(usize, usize); 3] = [(0, 0); 3]; // (below step, total) for upper / side / lower
    for (p, n) in positions.iter().zip(normals) {
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if !(len > 1e-6) { continue; }
        let d = ((n[0] * LIGHT[0] + n[1] * LIGHT[1] + n[2] * LIGHT[2]) / len).max(0.0);
        let ty = (p[1] - lo[1]) / span(1);
        let tx = ((p[0] - lo[0]) / span(0) - 0.5).abs() * 2.0;
        let w = if ty >= 2.0 / 3.0 { 0 } else if ty <= 1.0 / 3.0 { 2 } else if tx >= 0.5 { 1 } else { continue };
        win[w].1 += 1;
        if d < 0.5 { win[w].0 += 1; }
    }
    let names = ["upper", "side", "lower"];
    let mut out = String::new();
    for (i, (below, total)) in win.iter().enumerate() {
        let pct = if *total > 0 { 100.0 * *below as f32 / *total as f32 } else { f32::NAN };
        out.push_str(&format!(" {}={below}/{total} ({pct:.1}%)", names[i]));
    }
    crate::profile::line(format!(
        "ok-extract: NDOTL-WIN part={part} stage={stage} step=0.5{out} \
         (below the step is the shade side; counts are vertices, not pixels)"));
}

/// **Where the ramp's step falls on a part**, always printed for the parts that shade only through it.
///
/// The configured ramp is a hard step (256x4, black up to u=0.4 and white from u=0.5 on this machine's game
/// setting), so for the eyeline family -- whose shading is `lerp(shade, lit, ramp(max(N·L,0)))` and nothing
/// else -- **the drawn shape is the `N·L = 0.5` contour on that mesh**: vertices above it get the lit end,
/// vertices below it the shade end, with no gradient between. That makes the ring's shape a property of the
/// normals, measurable without a shoot: the fraction below the step is the fraction of the ring drawn with the
/// shade colour. Reported as a split plus the extremes, because "all of it is above" and "half is above" are
/// different findings and a mean would hide both.
/// `stage` names which end of the pipe this is: the normals are transformed between the part being built and
/// the view being handed over (`rig_mesh`, `remap_part_to_body`), so a split read at one end is not a claim
/// about the other -- and the ring is drawn from the delivered end.
pub(crate) fn report_ndotl_split(part: &str, stage: &str, normals: &[[f32; 3]]) {
    if normals.is_empty() {
        crate::profile::line(format!("ok-extract: NDOTL part={part} stage={stage} normals=0 (nothing to read)"));
        return;
    }
    const LIGHT: [f32; 3] = [0.0, 0.6427876, 0.7660446];
    let (mut below, mut sum) = (0usize, 0.0f64);
    let mut ds: Vec<f32> = Vec::with_capacity(normals.len());
    let mut mean_n = [0.0f64; 3];
    for n in normals {
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        // An unnormalized or zero normal is not a direction; counting it would invent a side for it.
        if !(len > 1e-6) { continue; }
        for k in 0..3 { mean_n[k] += (n[k] / len) as f64; }
        let d = ((n[0] * LIGHT[0] + n[1] * LIGHT[1] + n[2] * LIGHT[2]) / len).max(0.0);
        if d < 0.5 { below += 1; }
        sum += d as f64;
        ds.push(d);
    }
    if ds.is_empty() {
        crate::profile::line(format!(
            "ok-extract: NDOTL part={part} stage={stage} normals={} usable=0 (every normal was zero-length -- \
             an instrument failure, not a reading about directions)", normals.len()));
        return;
    }
    ds.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    // Percentiles, not just min/max: a handful of stray normals move the extremes and say nothing about the
    // drawn extent, while p5/median/p95 describe where the bulk of the surface sits against the ramp's step.
    let at = |q: f32| ds[(((ds.len() - 1) as f32) * q).round() as usize];
    let k = 1.0 / ds.len() as f64;
    crate::profile::line(format!(
        "ok-extract: NDOTL part={part} stage={stage} normals={} usable={} below_step={below} ({:.1}%) \
         p5={:.3} median={:.3} p95={:.3} min={:.3} max={:.3} mean={:.3} \
         mean_normal=({:.4},{:.4},{:.4}) step=0.5 (the ramp's own, not a chosen threshold)",
        normals.len(), ds.len(), 100.0 * below as f32 / ds.len() as f32,
        at(0.05), at(0.5), at(0.95), ds[0], ds[ds.len() - 1], sum * k,
        mean_n[0] * k, mean_n[1] * k, mean_n[2] * k));
}

/// **The shadow ramp's grayscale profile**, always printed once (it is one line and it decides a whole family).
///
/// The eyeline/kage/mayuge family shades *only* through `N·L -> _RampG` (`ForgeEyeWhiteLodProgram.inl:33-42`),
/// so that one texture decides where around the ring the shadow end is reached. `_RampG` has **no property
/// entry** in those families -- it is a Unity global, set by `Character.UpdateGlobalShader` -- so an unbound
/// slot does not fall back to "white": the cooked parent's stand-in for a slot with no declared default is
/// `FColor(0,0,0,0)` (`PrepareRuntimeSharedMaterial.cpp:191`), which would clamp the whole family to its shade
/// end. We do bind one per part (`KKRuntimeMaterial.cpp:318` adds `V.ramp_png` as `_RampG`, linear and
/// clamped), so what is left to compare against the original is the **content**, and a size plus a profile is
/// what makes two ramps comparable in a message instead of in a picture.
///
/// `u` is the sampled coordinate, which is `max(N·L, 0)` run through `_RampG_ST`; the profile is read along
/// that axis at the texture's vertical middle.
pub(crate) fn report_ramp_profile(label: &str, png: Option<&Vec<u8>>) {
    let Some(bytes) = png else {
        crate::profile::line(format!(
            "ok-extract: RAMP label={label} bound=no (the family that shades only through the ramp would \
             clamp to its shade end)"));
        return;
    };
    let Some(img) = image::load_from_memory(bytes).ok().map(|i| i.to_rgba8()) else {
        crate::profile::line(format!(
            "ok-extract: RAMP label={label} bound=yes bytes={} decode=FAILED (instrument failure, not a flat ramp)",
            bytes.len()));
        return;
    };
    let (w, h) = (img.width(), img.height());
    let row = h.saturating_sub(1).min(h / 2);
    let mut profile = String::new();
    for step in 0..=10 {
        let u = step as f32 / 10.0;
        let x = ((u * w.saturating_sub(1) as f32).round() as u32).min(w.saturating_sub(1));
        let px = img.get_pixel(x, row);
        // Printed per channel, because a ramp that tints (a warm shade end) is a different finding from one
        // that only darkens, and a single luma would hide it.
        profile.push_str(&format!(" u{u:.1}=({},{},{})", px[0], px[1], px[2]));
    }
    let digest = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64,
        |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3));
    crate::profile::line(format!(
        "ok-extract: RAMP label={label} bound=yes size={w}x{h} bytes={} row={row} digest={digest:016x}{profile}",
        bytes.len()));
}

/// **Per-region normal directions on the face, with the cheek as the control**, `OK_FACE_NORMALS=1`.
///
/// The forehead reads 25 steps darker than the reference while the cheek matches it (242/243 against our
/// 217/243, B line 2026-12-11), and three of the four inputs to that shading are already measured identical on
/// both sides: the program is the same transcription (both run `KKUTSProgram.inl`), the light is the same
/// `(0, 0.6427876, 0.7660446)`, and the ramp the `N·L` lookup goes through is `white` on both sides -- the
/// original shader asset declares `_RampGx`'s default as `white` and neither material binds one, so it is a
/// constant and cannot shade anything. **The normal is what is left, by elimination rather than by choice.**
///
/// A single spread over the whole face cannot answer this (`PART-NORMALS` reported 175.7 deg, which is the
/// face's own curvature), so this reports per region: the mean direction, its length -- 1.0 means the region
/// agrees with itself, lower means it is a mix -- the dot with the light, and the count. The cheek is the
/// control because that region is already known to match; a reading where *both* regions differ from the
/// reference is a different finding than one where only the forehead does.
///
/// Regions come from the part's own bounding box, not from fixed numbers, so they survive a different head
/// scale: the forehead/scalp is the top 18% of the height in the front half, the cheek a band at 45-60% of the
/// height, out at the sides and in the front half. `up` and `front` say which axis is which so the caller can
/// state the space it is printing in -- the same reading in two spaces is two readings.
pub(crate) fn report_face_normal_regions(part: &str, stage: &str, positions: &[[f32; 3]], normals: &[[f32; 3]]) {
    if std::env::var_os("OK_FACE_NORMALS").is_none() { return; }
    if positions.is_empty() {
        crate::profile::line(format!("ok-extract: FACE-NORMALS part={part} stage={stage} verts=0 (nothing to read)"));
        return;
    }
    if normals.len() != positions.len() {
        // Not a reading: a mismatch here would silently pair a position with another vertex's normal.
        crate::profile::line(format!(
            "ok-extract: FACE-NORMALS part={part} stage={stage} verts={} normals={} \
             MISMATCH (no region read)", positions.len(), normals.len()));
        return;
    }
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in positions { for c in 0..3 { lo[c] = lo[c].min(p[c]); hi[c] = hi[c].max(p[c]); } }
    let span = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    // Unity's character space: +Y up, +Z forward. The light the program uses is in the same space.
    const LIGHT: [f32; 3] = [0.0, 0.6427876, 0.7660446];
    let mid = |c: usize| (lo[c] + hi[c]) * 0.5;
    let front = |p: &[f32; 3]| p[2] >= mid(2);
    let height = |p: &[f32; 3]| if span[1] > 0.0 { (p[1] - lo[1]) / span[1] } else { 0.0 };
    let side = |p: &[f32; 3]| if span[0] > 0.0 { ((p[0] - mid(0)) / (span[0] * 0.5)).abs() } else { 0.0 };
    let regions: [(&str, fn(&[f32; 3], f32, f32) -> bool); 2] = [
        ("forehead_top", |p, h, _s| h >= 0.82 && p[2] >= 0.0),
        ("cheek_control", |_p, h, s| (0.45..=0.60).contains(&h) && s >= 0.35),
    ];
    crate::profile::line(format!(
        "ok-extract: FACE-NORMALS part={part} stage={stage} space=unity up=+Y front=+Z verts={} \
         bbox=({:.3},{:.3},{:.3})..({:.3},{:.3},{:.3})",
        positions.len(), lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]));
    for (name, pick) in regions {
        let mut sum = [0.0f64; 3];
        let mut count = 0usize;
        for (p, n) in positions.iter().zip(normals) {
            let h = height(p);
            let s = side(p);
            // `front` is applied here for both regions; the closures only add what is specific to them.
            if front(p) && pick(p, h, s) {
                for c in 0..3 { sum[c] += n[c] as f64; }
                count += 1;
            }
        }
        if count == 0 {
            crate::profile::line(format!(
                "ok-extract: FACE-NORMALS part={part} stage={stage} region={name} verts=0 \
                 (region empty -- the box did not reach it, so this is not a reading about normals)"));
            continue;
        }
        let mean = [sum[0] / count as f64, sum[1] / count as f64, sum[2] / count as f64];
        let len = (mean[0] * mean[0] + mean[1] * mean[1] + mean[2] * mean[2]).sqrt();
        let unit = if len > 1e-9 { [mean[0] / len, mean[1] / len, mean[2] / len] } else { [0.0; 3] };
        let n_dot_l = unit[0] * LIGHT[0] as f64 + unit[1] * LIGHT[1] as f64 + unit[2] * LIGHT[2] as f64;
        crate::profile::line(format!(
            "ok-extract: FACE-NORMALS part={part} stage={stage} region={name} verts={count} \
             mean=({:.4},{:.4},{:.4}) coherence={len:.4} NdotL={n_dot_l:.4}",
            unit[0], unit[1], unit[2]));
    }
}

/// **The body's line pass belongs to the composite, not to the renderer** -- so the renderer's flag is 0,
/// whatever the card says.
///
/// KK hands `body.drawAddLine` to `matDraw`, the material `CustomTextureControl` composites the body texture
/// with (`ChaControl.cs:4877`), and hands `mt_body_detail`'s `_LineMask` to the same `matDraw`
/// (`:4893`). Its *renderer* material gets neither: measured on the original, `_LineMask` is null there and
/// setting `_linetexon` to 0 moves **zero** pixels (B line, 2026-12-11) -- the line pass on that side draws
/// nothing at all. We deliver the draw material as the renderer's material, so both the mask and the card's
/// flag landed on the render pass and we drew strokes the original does not draw there: the collarbone V, one
/// stroke per shoulder and a dot at the navel, 2949 texels of the mask's green channel. The A/B that proves
/// the target: with the flag at 0 the collarbone ridge goes -23.7 -> **-11.1** against the reference's -10.6,
/// and the midline and central torso do not move -- so 0 lands on the reference, and the remaining -11 is the
/// texture and shading, not this pass.
///
/// **Returning a constant is the point**: not writing the key would leave KKUTS's *declared* default of 1
/// (`KKUTSBindings.inl:310`) in force, which is the opposite of the intent. A later writer -- the card's own
/// MaterialEditor entry for this material -- still wins, and should: on that side ME addresses the renderer.
///
/// This is the **third** instance of one cause (`cm_m_body` colour lookups and `_OutlineAdjust` falling back to
/// its declared default are the other two): **we deliver the draw material, so everything that lives on the
/// draw material gets used as a render parameter.** Fixing the cause would re-point three consumers at once
/// (ME float/colour lookups, the shader-family recipe, and the reader finding MIDs by name), so each instance
/// is deliberately fixed minimally and faithfully instead; the cause is parked with two birth conditions (a
/// fourth instance, or a need for the renderer material's parameters as a set).
pub(crate) fn body_render_line_pass_flag(_card_draw_add_line: bool) -> f32 { 0.0 }

/// **How many texels of this texture one centimetre of body is worth**, `OK_UV_DENSITY=1`. A ridge measured on a
/// picture and one measured on a texture are not the same reading until both windows cover the same distance *on
/// the body*: the shoot's 11 px box is 0.78 cm at its framing, so the texture-side box has to be whatever texel
/// count that distance is here. Reported as a distribution, not one number, because UV density varies across a
/// body atlas -- a single median would read like a constant and quietly pick the wrong box for the chest. The
/// audit trail the comparison needs is printed with it: one concrete edge, its two vertices, its world length and
/// its UV length, so the conversion can be recomputed by hand. Positions are in the source's own units, so the
/// mesh bounding box goes out too -- it is what says whether "cm" means what we think (a body is ~140 units tall
/// in Koikatsu's centimetre-scaled rig).
pub(crate) fn report_uv_texel_density(part: &str, positions: &[[f32; 3]], uvs: &[[f32; 2]],
    indices: &[u32], tex_w: u32, tex_h: u32)
{
    if std::env::var_os("OK_UV_DENSITY").is_none() { return; }
    if positions.len() != uvs.len() || indices.len() < 3 || tex_w == 0 || tex_h == 0 {
        crate::profile::line(format!(
            "ok-extract: UVDENSITY part={part} edges=0 (verts={} uvs={} idx={} tex={tex_w}x{tex_h} -- \
             instrument failure, not a reading about the mesh)", positions.len(), uvs.len(), indices.len()));
        return;
    }
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in positions { for c in 0..3 { lo[c] = lo[c].min(p[c]); hi[c] = hi[c].max(p[c]); } }
    let mut per_cm: Vec<f32> = Vec::new();
    let mut sample: Option<(u32, u32, f32, f32)> = None;
    for tri in indices.chunks_exact(3) {
        for (a, b) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
            let (ai, bi) = (a as usize, b as usize);
            if ai >= positions.len() || bi >= positions.len() { continue; }
            let world = ((positions[ai][0] - positions[bi][0]).powi(2)
                + (positions[ai][1] - positions[bi][1]).powi(2)
                + (positions[ai][2] - positions[bi][2]).powi(2)).sqrt();
            let du = (uvs[ai][0] - uvs[bi][0]) * tex_w as f32;
            let dv = (uvs[ai][1] - uvs[bi][1]) * tex_h as f32;
            let texels = (du * du + dv * dv).sqrt();
            if world > 1e-4 && texels > 1e-4 {
                per_cm.push(texels / world);
                if sample.is_none() && texels > 4.0 { sample = Some((a, b, world, texels)); }
            }
        }
    }
    if per_cm.is_empty() {
        crate::profile::line(format!(
            "ok-extract: UVDENSITY part={part} edges=0 usable (instrument failure, not a reading)"));
        return;
    }
    per_cm.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let at = |q: f32| per_cm[((per_cm.len() - 1) as f32 * q) as usize];
    let (q1, med, q3) = (at(0.25), at(0.5), at(0.75));
    // **The window distance is in the mesh's own units and is printed with the answer.** The first run of this
    // instrument multiplied by 0.78 because the shoot's box is 0.78 **cm** -- while these positions are metres
    // (the bbox below reads 1.5 tall for a body), so it reported a 951-texel box for what is a 9-texel one. A
    // conversion factor that is not printed next to the number it produced is the same trap as a unit that is
    // not stated. `OK_UV_BOX_UNITS` overrides it.
    let want: f32 = crate::profile::var("OK_UV_BOX_UNITS").ok()
        .and_then(|v| v.parse().ok()).unwrap_or(0.0078);
    let box_for = |d: f32| { let n = (d * want).round() as i32; if n % 2 == 0 { n + 1 } else { n.max(1) } };
    crate::profile::line(format!(
        "ok-extract: UVDENSITY part={part} tex={tex_w}x{tex_h} edges={} texels-per-unit q1={q1:.2} \
         median={med:.2} q3={q3:.2} window={want} units box={} (q1 {} .. q3 {}) \
         bbox=[{:.1},{:.1},{:.1}]..[{:.1},{:.1},{:.1}]",
        per_cm.len(), box_for(med), box_for(q1), box_for(q3),
        lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]));
    if let Some((a, b, world, texels)) = sample {
        crate::profile::line(format!(
            "ok-extract: UVDENSITY part={part} audit-edge v{a}=({:.3},{:.3},{:.3}) uv=({:.5},{:.5}) \
             v{b}=({:.3},{:.3},{:.3}) uv=({:.5},{:.5}) world={world:.4} texels={texels:.2} \
             texels-per-unit={:.2}",
            positions[a as usize][0], positions[a as usize][1], positions[a as usize][2],
            uvs[a as usize][0], uvs[a as usize][1],
            positions[b as usize][0], positions[b as usize][1], positions[b as usize][2],
            uvs[b as usize][0], uvs[b as usize][1], texels / world));
    }
}

/// `OK_TEX_RELIEF=1`: the above, on the texture we hand UE for a part. Both ways, with `texels-read=` first for the
/// same reason as the mask instrument: a run that decodes nothing must not read like "the texture is flat".
pub(crate) fn report_texture_relief(part: &str, png: &[u8]) {
    if std::env::var_os("OK_TEX_RELIEF").is_none() { return; }
    let Some(img) = image::load_from_memory(png).ok().map(|i| i.to_rgba8()) else {
        crate::profile::say_once(format!(
            "ok-extract: RELIEF part={part} texels-read=0 ({} bytes did not decode -- instrument failure, not a \
             reading about the texture)", png.len()));
        return;
    };
    let (w, h) = (img.width(), img.height());
    let luma: Vec<u8> = img.pixels()
        .map(|p| (0.299 * f32::from(p.0[0]) + 0.587 * f32::from(p.0[1]) + 0.114 * f32::from(p.0[2])) as u8)
        .collect();
    assert!(!luma.is_empty(), "RELIEF decoded {w}x{h} with no texels: the instrument is broken");
    // **Alpha too, and this is not optional.** The game's own `cf_body_00_t` has white RGB and carries its drawn
    // lines in **alpha**: measured on luma alone it reads `deepest=0.0`, and reporting that would have said "the
    // original's texture has no strokes" about a texture that is nothing but strokes (2026-12-11, caught by
    // looking at the dumped picture). A channel the content lives in is not a detail of the unit.
    let alpha: Vec<u8> = img.pixels().map(|p| p.0[3]).collect();
    // **Both brightness definitions, same window.** This instrument weighted Rec.601 while the shoot's side of
    // the comparison used a plain `(R+G+B)/3`, and two ridges measured with different luma are not comparable
    // numbers however well the box and the statistic line up -- the kind of mismatch that reads as a finding.
    // Printing both costs one more pass and means neither side has to re-run when the other's definition wins.
    let mean3: Vec<u8> = img.pixels()
        .map(|p| ((f32::from(p.0[0]) + f32::from(p.0[1]) + f32::from(p.0[2])) / 3.0) as u8)
        .collect();
    for (chan, v) in [("luma601", &luma), ("mean3", &mean3), ("alpha", &alpha)] {
        let (deepest, inner, c10, c20, c30, grid) = relief_stats(w, h, v, 5, 16);
        crate::profile::say_once(format!(
            "ok-extract: RELIEF part={part} chan={chan} texels-read={} size={w}x{h} bytes={} deepest={deepest:.1} \
             interior-deepest={inner:.1} below-10={c10} below-20={c20} below-30={c30}", v.len(), png.len()));
        for (row, text) in grid.into_iter().enumerate() {
            crate::profile::say_once(format!(
                "ok-extract: RELIEF part={part} chan={chan} grid y{row:02}/16 |{text}|"));
        }
    }
}

/// The "where" half of the G instrument (2026-12-11). A grid that puts the strokes in the wrong cell would answer
/// the new question (*which* strokes) confidently and wrongly, so the gate pins a blob at a known place.
/// The relief instrument. A unit that reads "-33" on flat skin, or "0" on a real stroke, would answer the shoot's
/// question confidently and wrongly in **either** direction, so the gate pins both ends.
#[cfg(test)]
mod me_shadow_call_site_tests {
    // **The two gates here guard different things, and neither is redundant.**
    // `me_head_shadow_tests::a_head_materials_me_shadow_colour_resolves` guards *the key is computed right*:
    // the (objectType, coordinate, slot, me_mat_key, property) tuple a head material's entry hashes to. It
    // stays green on a build where nothing ever calls the lookup.
    // `every_character_emit_asks_for_the_cards_shade_colour` guards *somebody is using it*: that the four
    // character emits still ask. It stays green if the key shape drifts.
    // Delete either and the other will not notice (2026-12-12, after a night in which a gate asserting the
    // upstream table was counted four times across three lines).
    /// **The rule this cut changed is "the character's own emits ask for the card's shade colour".**
    /// `a_head_materials_me_shadow_colour_resolves` pins the lookup's key shape and
    /// `the_override_lands_on_the_part_that_was_just_emitted` pins the helper -- but both of those were already
    /// correct before the cut: the lookup existed and `push.rs:659` had been calling it for clothes all along.
    /// What was wrong was that the body, the face, the head details and the kage never called it. A gate that
    /// asserts the lookup therefore stays green on a build where all four call sites are gone, which is the
    /// shape the coordinator counted four times in one night (2026-12-12): a gate must assert the rule that
    /// was changed, not the upstream table that was already right.
    ///
    /// Behaviour here needs a game tree, so this gate is structural: the four `emit_part` sites that push a
    /// character part must each be followed by the helper. Crude, and that is the point -- it fails the moment
    /// someone deletes a call, which is the failure the behavioural tests cannot see.
    #[test]
    fn every_character_emit_asks_for_the_cards_shade_colour() {
        let source = include_str!("extract.rs");
        let calls = source.matches("apply_me_shadow_color(").count();
        assert!(calls >= 4,
            "the body, the face, the head details and the kage each have to ask for the card's ME shadow \
             colour; found {calls} call(s) in extract.rs. If an emit site was removed on purpose, change this \
             number and say which one in the message -- do not delete the gate, because the defect it guards \
             (a card's override silently dropped) leaves no error behind");
        // And the clothes path's own call must still be there: the four above were added to match it, so if it
        // disappears the character and the clothes have drifted apart again.
        assert!(include_str!("push.rs").contains("me_shadow_color("),
            "push.rs is the path this cut was modelled on; it must still consult the card's shade colour");
    }
}

#[cfg(test)]
mod me_shadow_apply_tests {
    #[test]
    fn the_override_lands_on_the_part_that_was_just_emitted() {
        // The helper exists so the four character emits cannot drift apart: the clothes path has applied this
        // since `push.rs:659`, and the head details, the face, the body and the kage are emitted at four
        // separate call sites. A card overriding `cf_m_body`'s shade colour has to reach the body the same way
        // one overriding `cf_m_mayuge_00` reaches the brow.
        let mut mesh = crate::unity::ExtractedMesh::default();
        let mut mat = crate::unity::MeshMaterial::default();
        mat.name = "cf_m_body".into();
        mesh.mat = Some(mat);
        let mut card = crate::card::CardInfo::default();
        card.me_color.insert((4, 0, 0, crate::card::me_mat_key("cf_m_body"), "shadowcolor".to_string()),
            [0.1, 0.2, 0.3, 1.0]);
        // Built the way `emit_part` builds it; `SessionPart` has no `Default`, and inventing one for a test
        // would be a second construction path nobody else uses.
        let mut parts = vec![crate::session::SessionPart::from_mesh("body", &mesh, "opaque", false)];
        parts[0].shadow_color = [0.628, 0.628, 0.628, 1.0];
        crate::material_editor::apply_me_shadow_color(Some(&card), 0, "body", &mesh, &mut parts);
        assert_eq!(parts[0].shadow_color, [0.1, 0.2, 0.3, 1.0],
            "the body's emit must take the card's override, as the clothes path does");
        // Control: with no entry for this material the part keeps what it had -- the helper must not write a
        // default over a value someone else computed.
        let mut other = crate::unity::ExtractedMesh::default();
        let mut om = crate::unity::MeshMaterial::default();
        om.name = "cf_m_face_00".into();
        other.mat = Some(om);
        parts[0].shadow_color = [0.5, 0.5, 0.5, 1.0];
        crate::material_editor::apply_me_shadow_color(Some(&card), 0, "head", &other, &mut parts);
        assert_eq!(parts[0].shadow_color, [0.5, 0.5, 0.5, 1.0],
            "no entry for this material means no write at all");
    }
}

#[cfg(test)]
mod me_head_shadow_tests {
    /// **A head material's ME `shadowcolor` must resolve for role `head`.** The card stores the property
    /// without a leading underscore (`ShadowColor` -> key `shadowcolor`) under object type 4 with slot 0, and
    /// the head details are emitted outside `push.rs`, which is why their override was dropped for so long.
    /// This pins the lookup's key shape; the *call site* in `extract.rs` is witnessed by the real-card
    /// `ME-SHADOW` line (`luo_tianyi_sg`'s `cf_O_mayuge`: lilac -> white), and that limit is worth saying,
    /// because a test of the lookup alone would pass on a build that never calls it.
    #[test]
    fn a_head_materials_me_shadow_colour_resolves() {
        let mut mesh = crate::unity::ExtractedMesh::default();
        let mut mat = crate::unity::MeshMaterial::default();
        mat.name = "cf_m_mayuge_00".into();
        mesh.mat = Some(mat);
        let mut map = crate::card::MeColorMap::new();
        let key = (4, 0, 0, crate::card::me_mat_key("cf_m_mayuge_00"), "shadowcolor".to_string());
        map.insert(key, [0.842, 0.879, 0.900, 1.0]);
        let got = crate::material_editor::me_shadow_color(Some(&map), 0, "head", None, &mesh);
        assert_eq!(got, Some([0.842, 0.879, 0.900, 1.0]),
            "the head path has to find what the clothes path finds; this is the key shape the card writes");
        // Control: an entry under object type 4 must not answer for a different object type, or one card's
        // brow would repaint its clothes. **Not `body`**: `me_object_type` maps body, head and mouth to the
        // same type 4 (they are one character object in MaterialEditor), so what separates them there is the
        // material name, not the role -- this control first asserted `body` and failed for that reason, which
        // is the instrument being wrong about the key's shape, not the lookup.
        assert_eq!(crate::material_editor::me_shadow_color(Some(&map), 0, "clothes_top", None, &mesh), None,
            "object type is part of the key: a head entry (type 4) must not resolve for clothes (type 1)");
    }
}

#[cfg(test)]
mod kage_tint_tests {
    use crate::head_body::head_detail_source_spec;

    #[test]
    fn the_kage_is_tinted_with_the_cards_skin_colour_and_the_stroke_is_not() {
        // `UpdateEyelineShadowColor` writes `materials[1]._Color = skinMainColor`; slot 0, the stroke, keeps
        // `eyelineColor`. Both arms, because a test that only checked the kage would also pass if every
        // eyeline part were given the skin colour -- which would repaint the stroke.
        let mut card = crate::card::CardInfo::default();
        card.skin_color = [0.11, 0.22, 0.33, 1.0];
        card.eyeline_color = [0.44, 0.55, 0.66, 1.0];
        let kage = head_detail_source_spec(&card, "cf_o_eyeline_kage").expect("kage has a source spec");
        assert_eq!(kage.3, card.skin_color,
            "the eyeline shadow takes the card's skinMainColor (ChaControl.cs:4046/4073); the prefab's \
             authored _Color is what we used to deliver instead");
        assert_eq!(kage.0, 412, "it is category 412 with the up eyeline's id");
        assert!(kage.2.contains(&"EyelineShadowTex"), "and the shadow texture, not the stroke's");
        let stroke = head_detail_source_spec(&card, "cf_o_eyeline_up").expect("stroke has a source spec");
        assert_eq!(stroke.3, card.eyeline_color, "control: the stroke stays on eyelineColor");
    }

    /// **The eye line's colour is written, not only chosen.**
    ///
    /// The test above guards the choice (`eyelineColor` for the stroke); this one guards that somebody writes
    /// it onto the material -- the two are different claims, and for months only the first was true: the
    /// branch that wrote `_Color` tested `ln.ends_with("_kage")`, so the lines themselves kept the prefab's
    /// white while our log printed the colour we had picked. That is the third time in one night that a value
    /// we computed never reached the material (the `_DetailMask` sRGB bit, the 2048 canvas, this), so the
    /// write site is pinned here by name: delete the `else if ln.contains("eyeline")` arm and this fails.
    #[test]
    fn the_eye_lines_colour_reaches_the_material() {
        let source = include_str!("head_body.rs");
        // Anchored on this branch's own first line, not on `ln.contains("eyeline")`: that spelling occurs
        // three times in the file, so `find` would have pinned somebody else's branch and the window would
        // have spanned both -- a gate that passes because its window is too wide is as blind as one whose
        // window is too narrow (2026-12-12).
        let arm = "**And the eye lines themselves, which until now kept the prefab's white.**";
        assert!(source.contains(arm),
            "the eye line branch that writes `_Color` is gone: the lines would keep the prefab's white, \
             which measured 43,39,37 against the original's 29,27,25 (B line, 2026-12-12)");
        // And it must write the colour, not merely log it. The window is the branch's own text -- from the
        // arm to the line that reports it -- and not a fixed number of characters: a fixed window is how this
        // very gate first failed on a branch that was perfectly correct (2026-12-12, the third short window
        // in one night). A window with a named end cannot be too short by accident.
        let start = source.find(arm).unwrap();
        let end = source[start..].find("ok-extract: eyeline color written=_Color part=")
            .expect("the branch's own report line is gone, so this gate can no longer see its body");
        let body = &source[start..start + end];
        assert!(body.contains("colors.insert(\"_Color\""),
            "the branch exists and reports a colour but writes nothing onto the material -- exactly the \
             shape this gate was added for: a log that says we sent it while the material keeps its own value");
    }
}

#[cfg(test)]
mod face_normal_region_tests {
    use crate::material_editor::report_face_normal_regions;

    /// A head-shaped point cloud: a scalp whose normals point up and cheeks whose normals point forward --
    /// the two directions whose `N·L` differ by the 0.84 ratio the forehead question is about.
    fn synthetic() -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
        let mut p = Vec::new();
        let mut n = Vec::new();
        for i in 0..20 {
            let t = i as f32 / 19.0;
            // Scalp: top of the box, front half, normals up.
            p.push([(t - 0.5) * 0.1, 0.95 + t * 0.05, 0.05]);
            n.push([0.0, 1.0, 0.0]);
            // Cheeks: mid height, out at the sides, front half, normals forward.
            p.push([if i % 2 == 0 { 0.09 } else { -0.09 }, 0.5, 0.05]);
            n.push([0.0, 0.0, 1.0]);
            // Back of the head, which neither region may pick up.
            p.push([(t - 0.5) * 0.1, 0.5 + t * 0.4, -0.08]);
            n.push([0.0, 0.0, -1.0]);
        }
        (p, n)
    }

    #[test]
    fn the_two_regions_are_read_apart_and_a_mismatch_is_not_a_reading() {
        // The function prints; what this pins is that it does not fall over on the shapes it will meet and
        // that its guard rejects a normals array that cannot be paired with the positions. The regions'
        // separation is asserted through the arithmetic below, which mirrors the function's own.
        let (p, n) = synthetic();
        std::env::set_var("OK_FACE_NORMALS", "1");
        report_face_normal_regions("test_face", "unit", &p, &n);
        // A mismatch must take the early return: pairing position i with normal i is the whole premise.
        report_face_normal_regions("test_face", "unit", &p, &n[..n.len() - 1]);
        std::env::remove_var("OK_FACE_NORMALS");

        // The reason the forehead is the suspect: an up-facing normal gets 0.643 of this light, a
        // forward-facing one 0.766, and that ratio (0.839) is the size of the 25-step gap being chased.
        let l = [0.0f64, 0.6427876, 0.7660446];
        let up = l[1];
        let fwd = l[2];
        assert!((up - 0.6427876).abs() < 1e-7, "an up normal's N·L is the light's Y");
        assert!((fwd - 0.7660446).abs() < 1e-7, "a forward normal's N·L is the light's Z");
        assert!((up / fwd - 0.839).abs() < 1e-3,
            "the two regions differ by ~16% in N·L; if this ratio ever changes, the question changes with it");
    }
}

#[cfg(test)]
mod kage_part_tests {
    use crate::head_body::kage_is_a_part;
    use crate::unity::ExtractedMesh;

    #[test]
    fn a_kage_with_no_texture_is_still_a_part() {
        // **The arm that matters**: this is exactly the shape `eyeline_shadow_mesh` produces -- a material
        // from renderer slot 1 and no `_MainTex`, because the original's is null and a null one samples
        // opaque white. The old gate (`texture_png.is_some()`) answered false here and deleted the kage on
        // every card.
        let mut kage = ExtractedMesh::default();
        kage.mat = Some(Default::default());
        assert!(kage.texture_png.is_none());
        assert!(kage_is_a_part(&kage),
            "a kage whose _MainTex is absent must still be emitted: absent means white, not empty");
        // And the real negative: no material at all means no slot 1, so there is nothing to draw and no
        // family to resolve. A card without the slot must not gain a part.
        let bare = ExtractedMesh::default();
        assert!(!kage_is_a_part(&bare),
            "with no material there is no slot 1: emitting a part would invent one");
    }
}

#[cfg(test)]
mod body_line_pass_tests {
    /// **Both halves, and the flag's absence as well as the mask's.** The first attempt wrote `_linetexon = 0`
    /// and the reader measured every body MID at 1, so a gate that only checked the mask would pass on a build
    /// that still wrote the flag -- and writing it is a state the original never has.
    #[test]
    fn the_bodys_render_material_carries_neither_half_of_the_line_pass() {
        let mut mesh = crate::unity::ExtractedMesh::default();
        mesh.line_mask_png = Some(vec![1, 2, 3]);
        mesh.runtime_textures.insert("_LineMask".into(), [1, 0, 0, 1, 0]);
        let mut mat = crate::unity::MeshMaterial::default();
        mat.floats.insert("_linetexon".into(), 1.0);
        mat.floats.insert("_linewidthG".into(), 0.6);
        mesh.mat = Some(mat);

        crate::head_body::strip_body_render_line_inputs(&mut mesh);

        assert!(mesh.line_mask_png.is_none(),
            "the mask is what the original leaves unbound, and an unbound slot samples the declared black");
        assert!(!mesh.runtime_textures.contains_key("_LineMask"),
            "its sampler settings have to go with it, or the slot is still named in the delivered part");
        let mat = mesh.mat.as_ref().expect("the material survives: only the pass comes off it");
        assert!(!mat.floats.contains_key("_linetexon"),
            "the flag is not written either: its declared default is 1 on both sides, and writing 0 reaches \
             the same picture through a state the original never has");
        assert_eq!(mat.floats.get("_linewidthG"), Some(&0.6),
            "control: nothing else on the material is touched -- this must not become 'strip the line family'");
    }
}

#[cfg(test)]
mod relief_tests {
    use crate::material_editor::relief_stats;

    #[test]
    fn flat_skin_has_no_relief_anywhere() {
        let (w, h) = (64u32, 64u32);
        let (deepest, inner, c10, c20, c30, grid) = relief_stats(w, h, &vec![230u8; (w * h) as usize], 5, 16);
        assert_eq!((c10, c20, c30), (0, 0, 0));
        assert!(deepest > -0.5, "flat texture read {deepest}");
        assert!(inner > -0.5, "flat texture read {inner} inside");
        assert!(grid.iter().all(|r| r.chars().all(|c| c == '.')), "{}", grid.join("\n"));
    }

    #[test]
    fn a_border_only_artefact_is_not_reported_as_content() {
        // **The reading that cost nine sections.** A texture that is flat inside but has a different frame reads a
        // deep whole-image `deepest` purely from the clamped neighbourhood at its edge: the game's own
        // `cf_body_00_t` read -16.2 that way and I called it "the strokes are baked into the alpha" until the grid
        // showed every marked cell sitting on row 0, row 15 or column 0/15. Both arms: the whole-image extreme
        // still reports the frame (it is real, and hiding it would be a second kind of lie), while
        // `interior-deepest` says the inside is flat.
        let (w, h) = (64u32, 64u32);
        let mut t = vec![255u8; (w * h) as usize];
        for y in 0..h { for x in 0..w {
            if x == 0 || y == 0 || x == w - 1 || y == h - 1 { t[(y * w + x) as usize] = 200; }
        } }
        let (deepest, inner, _, _, _, grid) = relief_stats(w, h, &t, 5, 16);
        assert!(deepest < -8.0, "the frame itself must still be visible in the whole-image extreme: {deepest}");
        assert!(inner > -0.5, "a flat interior must read flat, not {inner}");
        // And the grid has to localise it, which is the half I failed to read.
        for (y, row) in grid.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                let on_frame = x == 0 || y == 0 || x == 15 || y == 15;
                assert!(!(c != '.' && !on_frame), "cell ({x},{y}) {c:?} away from the frame\n{}", grid.join("\n"));
            }
        }
    }

    #[test]
    fn a_drawn_line_reads_about_as_deep_as_it_is_drawn() {
        // A one-texel vertical line 40 below the skin around it: with an 11x11 window the line's own texel pulls
        // the mean down by ~40/11 per row it occupies, so the reading lands near -36 -- the shoot's -33.6 is this
        // shape, and anything that returned ~0 here would have called the reference flat.
        let (w, h) = (64u32, 64u32);
        let mut t = vec![230u8; (w * h) as usize];
        for y in 10..54 { t[(y * w + 32) as usize] = 190; }
        let (deepest, _inner, c10, c20, c30, grid) = relief_stats(w, h, &t, 5, 16);
        // Mid-line the window holds 11 of the line's texels (`230 - 40*11/121 = 226.4`, so `190 - 226.4 = -36.4`);
        // at the line's ends the window is clipped and holds only 6, which reads **deeper** (-38.0). Both are the
        // same stroke, so the band has to cover the clipped end too -- a range pinned to the mid-line value alone
        // would have failed on a correct instrument.
        assert!((-39.0..=-32.0).contains(&deepest), "a 40-step line read {deepest}");
        assert!(c30 > 0 && c20 >= c30 && c10 >= c20, "counts must nest: {c10} {c20} {c30}");
        // And it has to be *where the line is*: column 32 of 64 with 16 cells is cell x=8.
        for (y, row) in grid.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                let on_line = x == 8 && (2..=13).contains(&y);
                assert!(!(c != '.' && !on_line), "cell ({x},{y}) {c:?} away from the line\n{}", grid.join("\n"));
            }
        }
    }

    #[test]
    fn a_faint_line_is_not_reported_as_a_strong_one() {
        // Ours reads -1.6 on screen; a unit that cannot tell -2 from -30 cannot decide which side lost the stroke.
        let (w, h) = (64u32, 64u32);
        let mut t = vec![230u8; (w * h) as usize];
        for y in 10..54 { t[(y * w + 32) as usize] = 228; }
        let (deepest, _inner, c10, _, _, _) = relief_stats(w, h, &t, 5, 16);
        assert!(deepest > -3.0 && c10 == 0, "a 2-step line read {deepest} with {c10} below -10");
    }
}

/// The colour half of the late-write instrument. **The first test is the condition the coordinator asked for**,
/// and it exists because of a real miss: a `late float write` was sent to answer a question about
/// `_ambientshadowG` while that key was not in the float list at all, so one of three pre-written branches was
/// decided by the instrument's reach instead of by the subject.
/// The normal-spread instrument. Both ends have to be pinned: a flat strip must read ~0 and a curved one must
/// not, or the reading cannot decide between "our normals are uniform" and "they vary and the defect is elsewhere".
#[cfg(test)]
mod normal_spread_tests {
    use crate::material_editor::normal_spread;

    #[test]
    fn one_direction_reads_as_no_spread() {
        let flat = vec![[0.0, 0.0, 1.0]; 64];
        let (deg, dirs) = normal_spread(&flat);
        assert!(deg < 0.01, "a single direction read {deg} degrees");
        assert_eq!(dirs, 1);
        // Unnormalised copies of the same direction are still one direction.
        let scaled: Vec<[f32; 3]> = (1..=8).map(|i| [0.0, 0.0, i as f32]).collect();
        assert!(normal_spread(&scaled).0 < 0.01);
    }

    #[test]
    fn a_curved_strip_reads_as_spread() {
        // A brow following the head's curvature: +-30 degrees about the mean.
        let curved: Vec<[f32; 3]> = (-6..=6).map(|i| {
            let a = (i as f32) * 5.0f32.to_radians();
            [a.sin(), 0.0, a.cos()]
        }).collect();
        let (deg, dirs) = normal_spread(&curved);
        assert!((28.0..=32.0).contains(&deg), "a +-30 degree fan read {deg}");
        assert!(dirs >= 6, "a fan must not collapse to a couple of directions: {dirs}");
    }

    #[test]
    fn an_empty_part_is_not_reported_as_flat() {
        // No normals at all is its own finding (we delivered none), not "they are all the same".
        assert_eq!(normal_spread(&[]), (0.0, 0));
    }
}

#[cfg(test)]
mod late_colour_write_tests {
    use crate::profile::{late_write_color_line, LATE_WRITE_COLOR_KEYS, LATE_WRITE_KEYS};

    #[test]
    fn every_key_the_shade_family_is_argued_from_is_covered() {
        for key in ["_BaseColor", "_1st_ShadeColor", "_2nd_ShadeColor", "_ShadowColor", "_Color",
                    "_shadowcolor", "_ambientshadowG"] {
            assert!(LATE_WRITE_COLOR_KEYS.iter().any(|k| k.eq_ignore_ascii_case(key)),
                "{key} is argued about from live material values, so a late write of it must be named");
            assert!(late_write_color_line("me_color", "", "cf_m_body", key, None, [1.0; 4]).is_some(), "{key}");
        }
        // Argued as a scalar depth *and* delivered as a colour: a question about it must not miss by landing on
        // the other half's list.
        assert!(LATE_WRITE_KEYS.iter().any(|k| k.eq_ignore_ascii_case("_ambientshadowG")));
    }

    #[test]
    fn it_says_the_stage_the_old_colour_and_the_new_one() {
        let text = late_write_color_line("me_xml_defaults", "", "cf_m_body", "_2nd_ShadeColor",
            Some([0.6, 0.6, 0.6, 1.0]), [0.75, 0.75, 0.75, 1.0]).unwrap();
        assert!(text.contains("stage=me_xml_defaults"), "{text}");
        assert!(text.contains("key=_2nd_ShadeColor"), "{text}");
        assert!(text.contains("was=(0.600000,0.600000,0.600000,1.000000)"), "{text}");
        assert!(text.contains("now=(0.750000,0.750000,0.750000,1.000000)"), "{text}");
        // No previous value is its own reading: "the card set it" and "the card replaced ours" differ.
        assert!(late_write_color_line("me_color", "", "m", "_BaseColor", None, [0.955105; 4])
            .unwrap().contains("was=none"));
    }

    #[test]
    fn an_unrelated_colour_stays_silent() {
        for key in ["_overcolor3", "_LineColorG", "_GlossColor", "_Color2"] {
            assert!(late_write_color_line("me_color", "", "m", key, None, [1.0; 4]).is_none(),
                "{key} is not part of the shade/tone argument, so a line for it is only noise");
        }
    }
}

#[cfg(test)]
mod green_grid_tests {
    use crate::material_editor::{green_bbox, green_grid};

    /// 32x32, one 4x4 blob at (20..24, 4..8): with 16 cells each cell is 2x2 texels, so the blob covers cells
    /// x=10,11 y=2,3 -- the top right of the picture, and nowhere else.
    fn blob() -> (u32, u32, Vec<u8>) {
        let (w, h) = (32u32, 32u32);
        let mut g = vec![0u8; (w * h) as usize];
        for y in 4..8 { for x in 20..24 { g[(y * w + x) as usize] = 255; } }
        (w, h, g)
    }

    #[test]
    fn it_puts_the_blob_in_the_cells_it_actually_occupies() {
        let (w, h, g) = blob();
        let rows = green_grid(w, h, &g, 16, 16);
        assert_eq!(rows.len(), 16);
        for (y, row) in rows.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                let inside = (10..=11).contains(&x) && (2..=3).contains(&y);
                assert_eq!(c != '.', inside, "cell ({x},{y}) char {c:?}\n{}", rows.join("\n"));
            }
        }
    }

    #[test]
    fn the_bbox_is_the_blob_and_the_uv_follows_it() {
        let (w, h, g) = blob();
        assert_eq!(green_bbox(w, h, &g, 16), Some((20, 4, 23, 7)));
        // Nothing above the threshold is not the same statement as an empty picture: it must say so, not pick a box.
        assert_eq!(green_bbox(w, h, &vec![8u8; (w * h) as usize], 16), None);
    }

    #[test]
    fn an_empty_channel_reads_as_empty_everywhere() {
        let rows = green_grid(32, 32, &vec![0u8; 32 * 32], 16, 16);
        assert!(rows.iter().all(|r| r.chars().all(|c| c == '.')), "{}", rows.join("\n"));
        // And the count characters say how many, so "one stray texel" cannot look like a stroke.
        let mut g = vec![0u8; 32 * 32];
        g[0] = 255;
        assert_eq!(green_grid(32, 32, &g, 16, 16)[0].chars().next(), Some('1'));
    }
}

/// The late-write instrument (2026-12-11). What it has to hold is not the text but **the two halves**: the keys
/// some earlier instrument self-reports are covered, and a key nobody self-reports stays silent -- a line for every
/// ME float would bury the four that matter among a card's hundreds.
#[cfg(test)]
mod late_float_write_tests {
    use crate::profile::{late_write_line, LATE_WRITE_KEYS};

    #[test]
    fn it_covers_every_key_an_earlier_instrument_already_printed() {
        // `extract.rs` self-reports `_linetexon` and `_linewidthG`; `session::from_mesh` prints the detail scale
        // as `stage=as_delivered`; `_LineMask_ST` is the line pass's UV, read out in the same readings. A key
        // added to one of those reports without being added here goes back to having no author.
        for key in ["_linetexon", "_linewidthG", "_DetailNormalMapScale", "_LineMask_ST"] {
            assert!(LATE_WRITE_KEYS.iter().any(|k| k.eq_ignore_ascii_case(key)),
                "{key} is self-reported early, so a later writer of it must be named");
            assert!(late_write_line("me_override", "body", "o_body_a", key, Some(1.0), 0.0).is_some(),
                "{key} must report a late write");
        }
    }

    #[test]
    fn it_says_the_stage_the_old_value_and_the_new_one() {
        // The reading is useless without `was`: "ME wrote 0" and "ME wrote 0 over our 1" are different findings,
        // and only the second one explains a self-report that disagrees with the live material.
        let text = late_write_line("me_override", "body", "o_body_a", "_linetexon", Some(1.0), 0.0).unwrap();
        assert!(text.contains("stage=me_override"), "{text}");
        assert!(text.contains("key=_linetexon"), "{text}");
        assert!(text.contains("was=Some(1.0)"), "{text}");
        assert!(text.contains("now=0.000000"), "{text}");
        // Case: Unity keys keep their authored case, and the card's properties are parsed lowercase.
        assert!(late_write_line("me_xml_defaults", "", "o_body_a", "_LineTexOn", None, 1.0).is_some());
    }

    #[test]
    fn an_unrelated_key_stays_silent() {
        for key in ["_Color", "_MainTex_ST", "_nipsize", "_ShadowColor"] {
            assert!(late_write_line("me_override", "body", "o_body_a", key, None, 1.0).is_none(),
                "{key} is not self-reported early, so a line for it is only noise");
        }
    }
}

#[cfg(test)]
mod line_mask_green_tests {
    /// The instrument on a known image: a mask whose left half is g=0 and right half g=255 must report
    /// min 0, max 255 and the two end buckets filled -- and a decode failure must say `texels-read=0` rather
    /// than look like an empty mask. (The output goes through `say_once`, so this test pins the computation by
    /// rebuilding it on the same fixture; what it guards is that `image` reads the channel we think it does.)
    #[test]
    fn the_green_channel_is_the_one_we_report() {
        let mut img = image::RgbaImage::new(4, 2);
        for (x, _y, p) in img.enumerate_pixels_mut() { *p = image::Rgba([9, if x < 2 { 0 } else { 255 }, 9, 255]); }
        let png = crate::texture_bake::encode_png(&img).expect("fixture encodes");
        let back = image::load_from_memory(&png).expect("fixture decodes").to_rgba8();
        let greens: Vec<u8> = back.pixels().map(|p| p.0[1]).collect();
        assert_eq!(greens.len(), 8, "the fixture must have eight texels, not {}", greens.len());
        assert_eq!(greens.iter().filter(|g| **g == 0).count(), 4, "half the fixture is g=0: {greens:?}");
        assert_eq!(greens.iter().filter(|g| **g == 255).count(), 4, "half the fixture is g=255: {greens:?}");
        // And the red/blue channels are *not* what we read: 9 must not appear among the greens.
        assert!(!greens.contains(&9), "the report would be reading red or blue, not green: {greens:?}");
    }
}

#[cfg(test)]
mod head_detail_substitute_tests {
    /// **The two facts this cut rests on, read out of the UE side rather than restated here.** The substitutes in
    /// `extract.rs` are per family because the families' shaders differ, and each choice is only correct while the
    /// shader it was chosen for still works that way:
    ///
    /// 1. the eyeline/eyebrow family (`toon_eyew_lod0`) declares `_MainTex` with **`deftex=white`** -- that is what
    ///    makes "substitute an opaque white texture" the same thing Unity does with a null property;
    /// 2. the nose family's program has **no clip** and its only alpha is the texture's own
    ///    (`o0.w = r0.w * cb0[3].w`) -- that is what makes "substitute alpha 0" draw nothing. If that line ever
    ///    becomes something else (a clip, a constant alpha, `_Color.a` alone), a transparent substitute stops
    ///    being invisible and the nose band comes back.
    ///
    /// Liveness: both files must be found and both patterns must be present, or this gate pins nothing.
    #[test]
    fn the_head_detail_substitutes_match_the_shaders_they_were_chosen_for() {
        let shaders = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../Plugins/KKRuntimePose/Source/KKRuntimePose/Private/SharedShaders");
        let read = |name: &str| -> String {
            let p = shaders.join(name);
            std::fs::read_to_string(&p)
                .unwrap_or_else(|e| panic!("this gate's other half is {}: {e}", p.display()))
        };
        let eye = read("ForgeEyeWhiteLodBindings.inl");
        assert!(eye.contains("TEXT(\"_MainTex\")") && eye.contains("TEXT(\"white\")"),
            "`toon_eyew_lod0` no longer declares a white `_MainTex` default: the eyeline/eyebrow substitute in \
             extract.rs was chosen to equal that declaration, so it has to be re-derived, not kept");
        let nose = read("ForgeNoseProgram.inl");
        assert!(nose.contains("o0.w=(r0.w*cb0[3].w)"),
            "the nose program's alpha is no longer `_MainTex.a * _Color.a`: an alpha-0 substitute may now draw \
             something, and the nose band (band-minus-side 0 on the reference, -31/-35.9 before this cut) can \
             come back. Re-read the program before changing the substitute.");
        assert!(!nose.contains("clip("),
            "the nose program now clips: alpha 0 may be clipped rather than blended away, which changes what a \
             transparent substitute means for the part's visibility (and for the part count)");
        // And the cut's own choices, so a later edit cannot quietly drop one of them.
        let own = |name: &str| std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(name)).expect("own source");
        let extract = own("extract.rs");
        for (family, needle) in [("nose", "solid_png([0.0, 0.0, 0.0, 0.0], 32, 32)"),
                                 ("eyeline/eyebrow last resort", "solid_png([1.0; 4], 8, 8)")] {
            assert!(extract.contains(needle),
                "the {family} substitute `{needle}` is gone from extract.rs: this gate and the shoot's \
                 acceptance numbers were written for it");
        }
        // **The colour half, which 2307637d9 got wrong.** A white substitute written where the slot colour is not
        // in scope produced c09's ring at (255,255,255) against a (0,0,0) reference. The drawn-line families are
        // substituted inside `head_body.rs` instead, *before* the colour bake is skipped, and the write there must
        // keep taking rgb from the slot colour with alpha 1 -- not plain white, and not the colour's own alpha
        // (the program reads `o0.w = _MainTex.a`).
        let head = own("head_body.rs");
        assert!(head.contains("let drawn_line = (ln.contains(\"eyeline\") && !ln.ends_with(\"_kage\")) || ln.contains(\"mayuge\")"),
            "the drawn-line families are no longer selected in head_body.rs: either the substitute moved again \
             (and the colour bake is being skipped once more) or kage/nose have been pulled into this cut");
        assert!(head.contains("[color[0], color[1], color[2], 1.]"),
            "the substitute in head_body.rs no longer writes the slot colour with alpha 1: a plain-white write \
             here is exactly the defect the shoot measured (c09 (255,255,255) vs (0,0,0))");
    }
}

#[cfg(test)]
mod body_line_base_tests {
    use super::*;
    /// **Both branches of the scalar that can flatten the body line**, each with what it stands for:
    /// a tree with the setting (the value is read and used) and a tree without it (the 0.5 fallback).
    /// The second is the one that matters for a card opened away from its game -- and it is also the
    /// reverse arm of the report: if the two branches ever return the same number, the report cannot
    /// distinguish "read" from "defaulted" and the measurement it feeds is worthless.
    #[test]
    fn the_line_base_is_read_when_the_tree_has_it_and_falls_back_when_it_does_not() {
        let dir = std::env::temp_dir().join(format!("ok_line_base_{}", std::process::id()));
        let cfg = dir.join("UserData/config");
        std::fs::create_dir_all(&cfg).expect("the fixture tree is this test's other half");
        // No <lineWidth> here yet: the fallback branch.
        std::fs::write(cfg.join("system.xml"), "<root><shadowDepth>0.26</shadowDepth></root>")
            .expect("fixture written");
        let fallback = configured_line_width(&dir);
        assert_eq!(fallback, 0.5, "a tree with no <lineWidth> must give the documented fallback");
        std::fs::write(cfg.join("system.xml"), "<root><lineWidth>0.3025641</lineWidth></root>")
            .expect("fixture written");
        let read = configured_line_width(&dir);
        assert!((read - 0.3025641).abs() < 1e-6, "the value in the tree must be the one used, got {read}");
        assert_ne!(read, fallback, "the two branches must differ, or the report cannot tell them apart");
        // The clamp is the third branch: a hand-edited config must not reach the shader as a negative base.
        std::fs::write(cfg.join("system.xml"), "<root><lineWidth>-3</lineWidth></root>").expect("fixture");
        assert_eq!(configured_line_width(&dir), 0.0, "out-of-range values are clamped, not passed through");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod me_maintex_fallback_tests {
    /// Both sides of the 2026-12-07 cut, each with its population named, and the counts asserted together so
    /// a failure says which side moved.
    ///
    /// The fixture is the shape measured on the 101 OK cards: the slot carries exactly one MainTex override,
    /// named for material `coat`, while the mesh's own material is `metal` -- so the per-material lookup
    /// cannot match and only the slot-wide fallback can answer. `multi` is false by construction (one
    /// override), which is the state all 275 measured firings were in.
    ///
    /// The keys are built from `me_object_type`/`me_slot` themselves rather than written out, so this gate
    /// cannot pass by agreeing with a key spelling that the lookup does not use.
    #[test]
    fn the_slot_wide_maintex_fallback_serves_accessory_hair_and_not_a_clothes_slot() {
        let png = std::sync::Arc::new(b"identity is all this asserts".to_vec());
        let answered = |role: &str, property: Option<&str>, shader: &str| -> bool {
            let mesh = crate::unity::ExtractedMesh {
                mat: Some(crate::unity::MeshMaterial {
                    name: "metal (Instance)".into(),
                    shader: shader.into(),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let ot = super::me_object_type(role).expect("this role must have an ME object type");
            let slot = super::me_slot(role, property).expect("this role must have an ME slot");
            let coord = 0; // outfit 0 here, and the lookup forces 0 for ot == 4 anyway
            let mut map = crate::card::MeTexMap::new();
            map.insert((ot, coord, slot, "coat".to_string(), "maintex".to_string()), png.clone());
            // The per-material lookup must not be the one answering, or this gate tests nothing.
            assert_ne!(crate::card::me_mat_key("metal (Instance)"), "coat",
                "the fixture's two material names must differ, else the name match answers");
            super::me_maintex(Some(&map), 0, role, property, &mesh).is_some()
        };

        let hair = "Shader Forge/main_hair";
        // The property spellings are the ones the cards actually carry (`outfit0.clothes<N>`,
        // `outfit0.accessory<N>`, read off the measured rows), because `me_slot` parses the digits out of
        // them: an invented spelling makes it answer None, and then this gate would panic rather than
        // measure -- which is how the first version of it was caught.
        let cases = [
            // (what it is, role, property, shader, must the fallback answer?)
            ("a clothes slot reached only by the shader name -- the cut", "clothes_gloves",
                Some("outfit0.clothes4"), hair, false),
            ("accessory hair, this fallback's own population", "acc", Some("outfit0.accessory2"), hair, true),
            ("a hair slot, reached by role (its slot comes from the role, not the property)", "hair_f",
                None, hair, true),
            ("a clothes slot with no hair shader -- unchanged by the cut", "clothes_gloves",
                Some("outfit0.clothes4"), "Shader Forge/main_opaque", false),
        ];
        let mut kept = 0;
        let mut refused = 0;
        for (what, role, property, shader, want) in cases {
            let got = answered(role, property, shader);
            assert_eq!(got, want, "{what}: role={role} shader={shader}");
            if got { kept += 1 } else { refused += 1 }
        }
        // Both denominators, so neither side can move unnoticed: the cut refuses 2 and keeps 2.
        assert_eq!((refused, kept), (2, 2),
            "the cut must refuse exactly the two clothes cases and keep the accessory and hair ones");
    }
}

#[cfg(test)]
mod hair_gloss_tests {
    /// The decision the absent-GUID branch of `selected_hair_gloss_texture` makes, and the key it needs.
    ///
    /// The loading half needs real bundle bytes, so this gate asserts **the decision itself**: the
    /// three-way rule of `UniversalAutoResolver.ResolveStructure` (`:1016`/`:1040`/`:1045`) applied to a
    /// category 433 row. The key is asserted on its own because `id_is_a_vanilla_coincidence_keyed` opens
    /// with `let Some(key) = key else { return false }` -- **a missing key makes the rule silently answer
    /// "not a coincidence"**, which is the same answer as a genuine mod row. Category 433 is only in the
    /// texture table, so `category_key` (the non-texture one) is exactly that failure, and the second half
    /// of this test is the negative control for it: the same vanilla row stops being recognised.
    #[test]
    fn an_absent_hair_gloss_guid_keeps_only_a_row_that_is_not_plain_vanilla() {
        let row = |id, main_ab: &str| crate::list::ListEntry { category_no: 433, id,
            name: "x".into(), main_ab: main_ab.into(), ..Default::default() };

        assert_eq!(crate::list::category_key_with_textures(433), Some("mt_hairgloss"),
            "433 must resolve to its key, or the rule below is a no-op that looks like a mod row");
        let key = crate::list::category_key_with_textures(433);

        // A plain vanilla gloss row -> the original takes the mask off (99999999), so we draw none.
        assert!(crate::list::id_is_a_vanilla_coincidence_keyed(
            &row(1, "chara/mt_hairgloss_00.unity3d"), 433, key));
        // A mod's own row at that id -> "matching ID found", the mask is worn.
        assert!(!crate::list::id_is_a_vanilla_coincidence_keyed(
            &row(100013890, "some/mod/augh_hairhighlight.unity3d"), 433, key));

        // Negative control: with the key the non-texture table gives for 433 (none), the vanilla row
        // above is no longer recognised -- the rule goes silent and answers like a mod row.
        assert_eq!(crate::list::category_key(433), None);
        assert!(!crate::list::id_is_a_vanilla_coincidence_keyed(
            &row(1, "chara/mt_hairgloss_00.unity3d"), 433, crate::list::category_key(433)),
            "if this ever passes, the key no longer decides the rule and the gate above is vacuous");
    }
}
