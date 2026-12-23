//! Hair and accessories of the open: hair parts and colours, accessory bundle sources and colouring, Material Editor shaders, and the worn clothes selection.
use super::*;

pub(crate) fn simple_iris_png() -> Option<Vec<u8>> {
    let w = 64u32;
    let mut img = image::RgbaImage::new(w, w);
    let cx = (w as f32 - 1.0) * 0.5;
    for y in 0..w {
        for x in 0..w {
            let dx = x as f32 - cx;
            let dy = y as f32 - cx;
            let r = (dx * dx + dy * dy).sqrt() / cx;
            let px = if r < 0.22 {
                image::Rgba([8, 8, 12, 255])
            } else if r < 0.72 {
                let t = ((r - 0.22) / 0.5).clamp(0.0, 1.0);
                image::Rgba([
                    (30.0 + 40.0 * t) as u8,
                    (80.0 + 50.0 * (1.0 - t)) as u8,
                    (180.0 + 40.0 * (1.0 - t)) as u8,
                    255,
                ])
            } else if r < 0.95 {
                image::Rgba([220, 230, 240, 255])
            } else {
                image::Rgba([0, 0, 0, 0])
            };
            img.put_pixel(x, y, px);
        }
    }
    crate::teximg::encode_rgba_owned(img)
}

pub(crate) fn display_hair(c: [f32; 4]) -> [f32; 4] {
    c
}

// ChaControl.ChangeSettingHairOutlineColor / ChangeSettingHairGlossColor.
pub(crate) fn set_hair_part_materials(meshes:&mut [ExtractedMesh], hair:&crate::card::HairPart) {
    for mesh in meshes {
        set_material_color(mesh,"_LineColor",hair.outline_color);
        if mesh.mat.as_ref().is_some_and(|m|is_native_hair_shader(&m.shader.to_ascii_lowercase())) || mesh.hair_shader_hint {
            set_material_color(mesh,"_GlossColor",hair.gloss_color);
        }
    }
}

pub(crate) fn hair_cols_for(card: &CardInfo, cat: i32) -> [[f32; 4]; 3] {
    let i = (cat - 101) as usize;
    if (101..=104).contains(&cat) && i < 4 {
        let p = &card.hair_parts[i];
        return [p.color, p.start_color, p.end_color];
    }
    // ChaControl.ChangeAccessoryColor rendHair: all three = parts[0].startColor.
    let p = &card.hair_parts[0];
    let c = if p.start_color[0] + p.start_color[1] + p.start_color[2] > 0.04 {
        p.start_color
    } else {
        p.color
    };
    [c, c, c]
}

#[allow(dead_code)]
pub(crate) fn hair_tint_for(card: &CardInfo, cat: i32) -> [f32; 4] {
    hair_cols_for(card, cat)[0]
}

/// `ChaControl.ChangeAccessoryColor` (ChaControl.cs:2598): a normal accessory
/// item's `_Color`/`_Color2`/`_Color3` come from the card's
/// `ChaFileAccessory.parts[slot].color[0..2]` and are combined through the
/// item's `_ColorMask` exactly like clothes (`MainTex * (
/// Color1*mask.r + Color2*mask.g + Color3*mask.b)`). `rendHair` renderers
/// instead use the hair start colour for all three (handled by `push_meshes`),
/// so hair-named meshes are skipped here.
/// Bundle bytes for an accessory entry (zipmod > override > vanilla abdata).
pub(crate) fn accessory_bundle_bytes(game_root:&Path,zip:Option<&Path>,entry:&ListEntry)->Option<crate::unity::SourceBytes> {let _spot=crate::profile::spot("accessory_bundle_bytes");
    accessory_bundle_source(game_root,zip,entry).map(|(bytes,_)|bytes)
}

pub(crate) fn accessory_clothes_plugins(game_root:&Path)->Vec<PathBuf> {
    // Asked for every accessory of every open (a walk of the plugins tree each time): once per view.
    crate::view_memo(format!("accessory_clothes_plugins|{}",game_root.display()),||accessory_clothes_plugins_now(game_root))
}
fn accessory_clothes_plugins_now(game_root:&Path)->Vec<PathBuf> {
    let mut pending=vec![game_root.join("BepInEx/plugins")];let mut found=Vec::new();
    while let Some(path)=pending.pop() {
        let Ok(entries)=crate::gamefs::read_dir(path) else {continue};
        for entry in entries.flatten() {
            let Ok(kind)=entry.file_type() else {continue};let path=entry.path();
            if kind.ok_is_dir() {pending.push(path);}
            else if path.file_name().and_then(|n|n.to_str()).is_some_and(|n| {
                n.eq_ignore_ascii_case("KKS_AccessoryClothes.dll") || n.eq_ignore_ascii_case("KK_AccessoryClothes.dll")
            }) {found.push(path);}
        }
    }
    found.sort();found
}

pub(crate) fn accessory_assignment(game_root:&Path,zip:Option<&Path>,entry:&ListEntry)->Option<crate::unity::AccessoryBodyBinding> {
    if crate::appearance::timings::measure("assignment.plugins",||accessory_clothes_plugins(game_root).is_empty()) {return None;}
    let shared=crate::appearance::timings::measure("assignment.source",||accessory_bundle_shared(game_root,zip,entry))?;
    let parsed=crate::unity::parse_bundle_ref(&shared.0);parsed.configure_game_references_from_zip(game_root,shared.1.as_deref());
    parsed.accessory_body_binding(&entry.main_data)
}
pub(crate) fn accessory_bundle_source(game_root:&Path,zip:Option<&Path>,entry:&ListEntry)->Option<(crate::unity::SourceBytes,Option<PathBuf>)> {
    accessory_bundle_shared(game_root,zip,entry).map(|shared|(shared.0.clone(),shared.1.clone()))
}
pub(crate) fn accessory_bundle_shared(game_root:&Path,zip:Option<&Path>,entry:&ListEntry)->Option<std::sync::Arc<(crate::unity::SourceBytes,Option<PathBuf>)>> {
    let key=(zip.map(Path::to_path_buf),entry.main_ab.clone(),entry.main_data.clone());
    if let Some(hit)=ACCESSORY_SOURCE_MEMO.with(|m|m.borrow().iter().find(|(k,_)|*k==key).map(|(_,v)|v.clone())) {return hit;}
    let found=accessory_bundle_source_uncached(game_root,zip,entry).map(std::sync::Arc::new);
    ACCESSORY_SOURCE_MEMO.with(|m|{let mut m=m.borrow_mut();if m.len()>=4{m.remove(0);}m.push((key,found.clone()));});
    found
}
pub(crate) fn accessory_bundle_source_uncached(game_root:&Path,zip:Option<&Path>,entry:&ListEntry)->Option<(crate::unity::SourceBytes,Option<PathBuf>)> {
    let contains = |bytes: &crate::unity::SourceBytes| entry.main_data.is_empty()
        || crate::unity::parse_bundle_ref(bytes).contains_prefab(&entry.main_data);
    // **Which of the three sources answered, and when none did, how far each got.** A `None` here is not "this part
    // has no bundle": it sends the caller on to whatever it falls back to -- for a head, the vanilla head bundle,
    // which is then asked for the mod's prefab and (rightly) says it has none, so the head and its face texture are
    // both gone and the face is drawn black (2026-12-17, `Haruno Chika`, `小柴郡`). The three outcomes it separates
    // are "the archive was not readable", "it was read but does not hold that prefab" and "nothing was tried".
    if std::env::var_os("OK_DEBUG_BUNDLE_SOURCE").is_some() {
        let found=zip.and_then(|z|crate::mods::zipmod_one_unity3d_source(z,&entry.main_ab));
        eprintln!("ok-extract: BUNDLESRC? cat={} id={} ab={} main_data={} zip={} zip_bytes={} contains={}",
            entry.category_no,entry.id,entry.main_ab,entry.main_data,
            zip.map(|z|z.to_string_lossy().into_owned()).unwrap_or_else(||"-".into()),
            found.as_ref().map(|(_,b)|b.len() as i64).unwrap_or(-1),
            found.as_ref().map(|(_,b)|contains(b)).map(|v|v.to_string()).unwrap_or_else(||"-".into()));
    }
    zip.and_then(|z|crate::mods::zipmod_one_unity3d_source(z,&entry.main_ab)
            .map(|(_,b)|b).filter(&contains)
            .inspect(|b|crate::mods::debug_bundle_source("mesh/entry-zip",&entry.main_ab,entry,Some(&z.to_string_lossy()),b))
            .map(|b|(b,Some(z.to_owned()))))
        .or_else(||crate::mods::override_bundle_with_source(&game_root.join("mods"),&entry.main_ab)
            .map(|(z,b)|(crate::unity::SourceBytes::from(b),z)).filter(|(b,_)|contains(b))
            .inspect(|(b,z)|crate::mods::debug_bundle_source("mesh/override",&entry.main_ab,entry,Some(&z.to_string_lossy()),b))
            .map(|(b,z)|(b,Some(z))))
        .or_else(||crate::gamefs::read_source(game_root.join("abdata").join(&entry.main_ab)).ok()
            .inspect(|b|crate::mods::debug_bundle_source("mesh/abdata",&entry.main_ab,entry,None,b))
            .map(|b|(b,None)))
}

/// Authored material colour (`_Color`/`_Color2`/`_Color3`/`_Color4`).
pub(crate) fn mat_color(mesh: &ExtractedMesh, key: &str) -> [f32; 4] {
    let is_hair = mesh.hair_shader_hint || mesh.mat.as_ref().is_some_and(|m|
        is_native_hair_shader(&m.shader));
    let is_glasses = mesh.mat.as_ref().is_some_and(|m| matches!(
        m.shader.to_ascii_lowercase().as_str(),
        "koikano/main_clothes_item_glasses" | "shader forge/toon_glasses_lod0"
    ));
    let default = match key {
        "_Color2" if is_hair => [0.7843137, 0.7843137, 0.7843137, 1.0],
        "_Color3" if is_hair => [0.5, 0.5, 0.5, 1.0],
        "_Color4" if is_glasses => [0.5019608, 0.5019608, 0.5019608, 1.0],
        _ => [1.0; 4],
    };
    mesh.mat.as_ref().and_then(|mm| mm.color(key)).unwrap_or(default)
}

pub(crate) fn ids_hit(ids: &[i64], set: &std::collections::HashSet<i64>) -> bool {
    !ids.is_empty() && ids.iter().any(|id| set.contains(id))
}

pub(crate) fn shift_length_bones(sk: &mut crate::pose::Skeleton, bones: &[(String, Option<f32>)], delta: f32) {
    if bones.is_empty() {
        return;
    }
    let mut hit = false;
    for tf in sk.tfs.values_mut() {
        if let Some((_, base)) = bones.iter().find(|(n, _)| n.eq_ignore_ascii_case(&tf.name)) {
            // ChaCustomHairComponent.Update assigns this absolute value every
            // frame. The prefab transform can already differ from baseLength.
            tf.pos[1] = base.unwrap_or(tf.pos[1]) + delta;
            hit = true;
        }
    }
    if hit {
        sk.rebuild_worlds();
    }
}

/// `ChaCustomHairComponent.Update`: `localY = baseLength + lerp(0, addLength, lengthRate)`.
pub(crate) fn apply_hair_accessory_length(
    meshes: &mut [ExtractedMesh],
    hint: &crate::unity::AccessoryColorUse,
    rate: f32,
) {
    let delta = hint.add_length * rate.clamp(0.0, 1.0);
    for m in meshes.iter_mut() {
        if crate::pose::accdiag_matches(&m.name) {
            eprintln!("ok-extract: ACCDIAG hair_length mesh={} rate={} add={} delta={} bones={:?}",
                m.name, rate, hint.add_length, delta, hint.length_bones);
        }
        if let Some(sk) = m.smr_skel.as_mut() {
            shift_length_bones(sk, &hint.length_bones, delta);
        }
    }
}

pub(crate) fn me_shader_color(
    card: &CardInfo,
    outfit: i32,
    property: &str,
    mesh: &ExtractedMesh,
    prop: &str,
) -> Option<[f32; 4]> {
    let ot = me_object_type("acc")?;
    let slot = me_slot("acc", Some(property))?;
    let mat = mesh.mat.as_ref().map(|mm| crate::card::me_mat_key(&mm.name))?;
    card.me_color
        .get(&(ot, outfit, slot, mat, prop.trim_start_matches('_').to_ascii_lowercase()))
        .copied()
}

pub(crate) const CLOTHES_PROP: [&str; 9] = [
    "ClothesTop", "ClothesBot", "ClothesBra", "ClothesShorts",
    "ClothesGloves", "ClothesPants", "ClothesSocks",
    "ClothesShoesInner", "ClothesShoesOuter",
];

pub(crate) type SelectedClothes = Option<(ListEntry, String, Option<PathBuf>)>;
pub(crate) type SelectedTopSubpart = Option<(i32, ListEntry, String, Option<PathBuf>)>;

/// **KKS_ClothingUnlocker**: on an unlocked outfit the game answers a clothes row's `Coordinate`, `NotBra` and
/// `HideShorts` with "0" (`ClothingUnlocker.Hooks.CheckOverride`, a Harmony postfix on `ListInfoBase.GetInfo`/
/// `GetInfoInt` for KeyType 8/46/106 while that character's clothes load). The rows are this open's own copies, so
/// answering here gives every reader of them (shorts and bra hiding, the bra's texture scale) the game's answer.
/// `OK_CLOTHING_UNLOCKER=0` turns it off.
pub(crate) fn apply_clothing_unlocker(card: &CardInfo, entry: &mut ListEntry) {
    if !card.clothing_unlocked || crate::profile::var("OK_CLOTHING_UNLOCKER").as_deref() == Ok("0") { return; }
    for key in ["Coordinate", "NotBra", "HideShorts"] {
        // Replace the key however the list spelled it, so `info` (case-insensitive) cannot find the old value first.
        entry.extra.retain(|k, _| !k.eq_ignore_ascii_case(key));
        entry.extra.insert(key.to_owned(), "0".to_owned());
    }
}

/// The GUID, id and archive the card wrote, for a resolve that was migrated to a GUID this open cannot place --
/// `None` when it was not migrated, or the old GUID is not placed either (see `select_card_clothes_as_listed`).
fn unmigrated_placement(r: &crate::card::ResolveInfo, index: &std::collections::HashMap<String, PathBuf>) -> Option<(String, i32, PathBuf)> {
    let old = r.migrated_from.as_deref().filter(|g| !g.trim().is_empty())?;
    let path = guid_path(index, old)?;
    Some((old.to_owned(), r.slot_before_migration.unwrap_or(r.slot), path.clone()))
}

pub(crate) fn select_card_clothes(
    card: &CardInfo, outfit: i32, vanilla: &ChaListCatalog,
    mod_catalog: &ChaListCatalog, index: &std::collections::HashMap<String, PathBuf>,
) -> Vec<SelectedClothes> {
    let mut v = select_card_clothes_as_listed(card, outfit, vanilla, mod_catalog, index);
    for (entry, _, _) in v.iter_mut().flatten() { apply_clothing_unlocker(card, entry); }
    v
}

fn select_card_clothes_as_listed(
    card: &CardInfo, outfit: i32, vanilla: &ChaListCatalog,
    mod_catalog: &ChaListCatalog, index: &std::collections::HashMap<String, PathBuf>,
) -> Vec<SelectedClothes> {
    let mut zip_lists = std::collections::HashMap::new();
    CLOTHES_PROP.iter().enumerate().map(|(kind, name)| {
        let cid = card.clothes_ids.get(kind).copied().unwrap_or(0);
        let cat = if kind < 7 { 105 + kind as i32 } else { 112 };
        let prop = format!("outfit{outfit}.ChaFileClothes.{name}");
        let resolve = card.resolves.iter().find(|r| r.property == prop);
        if resolve.is_none() && cid == 0 { return None; }
        let (mut guid, mut slot, local) = match resolve {
            Some(r) => (r.mod_id.clone(), r.slot, 0),
            None => (String::new(), cid, cid),
        };
        let mut zip_path = if guid.is_empty() { None } else { guid_path(index, &guid).cloned() };
        // **A migration whose new GUID this open cannot place is not made** -- Sideloader migrates only when the new
        // GUID's manifest is loaded (`if (Sideloader.GetManifest(item.GUIDNew) != null)`, UniversalAutoResolver.cs
        // 1322/1332). An OK card made before blank `guidNew`s read as the manifest's own GUID (2026-12-22) holds its
        // top under the GUID it wrote (`kks.trial.clothes`) and has no answer for `kks.backport.clothes`: CrowdAPNG
        // C048/C049 lost their see-through overwear. Back to what the card wrote when only that is placed.
        if zip_path.is_none() {
            if let Some((g, s, p)) = resolve.and_then(|r| unmigrated_placement(r, index)) {
                (guid, slot, zip_path) = (g, s, Some(p));
            }
        }
        // Without an archive (no GUID, one a StripAll migration removed, or one not installed) the id belongs to this
        // slot's own category, as in Sideloader: the vanilla list, then (no GUID) a mod item with that id. The vanilla
        // `get_slot` tries the category first and, failing that, any category; an answer from another category is
        // dropped here, never worn: C041's jacket `kks.co_top_70` id 343, StripAll-ed by KK_Backport_Compatibility,
        // came out as the seal head accessory 122/343 at the feet instead of the jacket 105/343 (2026-11-29).
        // Asked through `get_slot` still, so an OK card's recorded answers (okLt "cat-slot") serve the same question.
        let entry = lookup_entry(vanilla, &mut zip_lists, zip_path.as_deref(), &guid, cat, slot, local)
            .filter(|e| zip_path.is_some() || e.category_no == cat)
            .or_else(|| {
                if guid.is_empty() {
                    mod_catalog.get(cat, slot).cloned().or_else(|| vanilla.get(cat, slot).cloned())
                } else { None }
            })?;
        Some((entry, guid, zip_path))
    }).collect()
}

pub(crate) fn select_card_top_subparts(
    card: &CardInfo, outfit: i32, top_type: i32,
    vanilla: &ChaListCatalog, mod_catalog: &ChaListCatalog,
    index: &std::collections::HashMap<String, PathBuf>,
) -> Vec<SelectedTopSubpart> {
    let mut v = select_card_top_subparts_as_listed(card, outfit, top_type, vanilla, mod_catalog, index);
    for (_, entry, _, _) in v.iter_mut().flatten() { apply_clothing_unlocker(card, entry); }
    v
}

fn select_card_top_subparts_as_listed(
    card: &CardInfo, outfit: i32, top_type: i32,
    vanilla: &ChaListCatalog, mod_catalog: &ChaListCatalog,
    index: &std::collections::HashMap<String, PathBuf>,
) -> Vec<SelectedTopSubpart> {
    if top_type != 1 && top_type != 2 { return vec![None;3]; }
    let prefix=if top_type==1 {"ClothesSailorSub"}else{"ClothesJacketSub"};
    let mut zip_lists = std::collections::HashMap::new();
    (0..3usize).map(|kind| {
        let suffix = ["A", "B", "C"][kind];
        let sid = card.sub_parts_id.get(kind).copied().unwrap_or(0);
        for name in [format!("{prefix}{suffix}")] {
            let prop = format!("outfit{outfit}.ChaFileClothes.{name}");
            if let Some(r) = card.resolves.iter().find(|r| r.property == prop) {
                let zip_path = guid_path(index, &r.mod_id).cloned();
                if let Some(entry) = lookup_entry(vanilla, &mut zip_lists, zip_path.as_deref(),
                    &r.mod_id, r.category_no, r.slot, 0) {
                    return Some((r.category_no, entry, r.mod_id.clone(), zip_path));
                }
            }
        }
        if top_type != 1 && top_type != 2 { return None; }
        let cat = (if top_type == 1 { 200 } else { 210 }) + kind as i32;
        // ChaControl.ChangeClothesTopPartsAsync -> LoadCharaFbxDataNoAsync: an id the lists do not hold falls back to
        // the part's default id (sailor {0,0,1}, jacket {0,1,1}), then to 0. C071's jacket top named sub part 122223,
        // a mod this installation lacks: the game drew the default shirt, we dropped the part (2026-12-01).
        let default = [[0, 0, 1], [0, 1, 1]][(top_type == 2) as usize][kind];
        // (the fallback ids are the game's own: a mod's list entry carries its slot, not that id)
        let find = |id: i32| vanilla.get(cat, id).cloned().or_else(|| mod_catalog.get(cat, id).cloned());
        find(sid).or_else(|| vanilla.get(cat, default).cloned()).or_else(|| vanilla.get(cat, 0).cloned())
            .map(|entry| (cat, entry, String::new(), None))
    }).collect()
}

/// First value: MaterialEditor.LoadShader can use this shader on Windows.
/// Second value: its Unity Shader declaration for `_rimV`, when available.
pub(crate) fn me_shader_registration(game_root: &Path, shader: &str) -> (bool, Option<bool>) {
    // Asked for every MaterialEditor shader override of every mesh in every open (~2500 times a card conversion):
    // once per view (crate::view_memo), whose tree and card answers it depends on.
    //
    // **The memo is an early return, so it labels itself.** The label is a thread-local the log reads
    // after the call; a memo hit does not run the body, so `me_shader_why` was never reached and the
    // line printed whatever the *previous* shader's call had set -- measured on the 101 OK cards, where
    // the same card and material printed `why=held-pending-reference` on its first open and `why=empty`
    // later, with a shader that is not empty (2026-12-08). Third time in this family (`tree`, then
    // `tree-cached`), so it is set **before** the call: the body overwrites it when it runs, and a hit
    // leaves `memo-hit` -- which is the truth, and distinguishable from every rule's own label.
    me_shader_why("memo-hit");
    crate::pack_memo(format!("me_shader_registration|{}|{shader}", game_root.display()), || me_shader_registration_now(game_root, shader))
}

fn me_shader_registration_now(game_root: &Path, shader: &str) -> (bool, Option<bool>) {
    // Whatever answered, the card being recorded gets the answer. The branches inside are not all name-only: the
    // first two read MaterialEditor's shader resources (`kks_decomp\plugins\KKS_Plugins\KKS_MaterialEditor`), and
    // they used to return without recording, so a card converted against an installation carried no answer for such
    // a shader and its own strict open asked a question nobody had written down (`okLt me-shader
    // xukmi/eyewplustess`, demo_C050, 2026-11-30).
    //
    // The lookup stays INSIDE the derivation, where it always was, and is not pulled in front of those branches:
    // the base library serves those same MaterialEditor resources as a shared resource, so every OK card made
    // before this recorded nothing for the stock Shader Forge shaders and still answers them from there. Asking the
    // card first would turn every one of those into a gap (`okLt me-shader shader forge/main_alpha`, CrowdAPNG C000
    // and 7 library tests, caught before this was committed).
    let found = me_shader_registration_derive(game_root, shader);
    if crate::tree_answers::recording() {
        crate::tree_answers::record("me-shader", shader.to_ascii_lowercase().as_bytes(), &found);
    }
    found
}

/// **Both generations' MaterialEditor registration lists, not just KKS's.** Only the KKS path was
/// built before 2026-12-07, so on a KK root nothing resolved and `me_shader_registration_derive`
/// accepted *any* shader name -- all 47 ME shader switches on the twelve KK cards took that exit.
/// KK's own list is in its decomp tree, 23 entries, all `Shader Forge/*`; KKS's has 41. A tree
/// carries one or the other, so trying both in order is enough, and the order only decides for a
/// tree holding both, which is why the line below says which one answered.
///
/// Split out of the `OnceLock` so it is testable: that lock freezes on the first call of the
/// process, so a gate that wanted two different roots could never get a second answer out of it.
pub(crate) fn me_shader_default_list(game_root: &Path) -> Option<(PathBuf, std::collections::HashSet<String>)> {
    const LISTS: [(&str, &str); 2] = [
        (r"kks_decomp\plugins\KKS_Plugins\KKS_MaterialEditor", "KKS"),
        (r"kk_decomp\plugins\KK_Plugins\KK_MaterialEditor", "KK"),
    ];
    let mut tried = Vec::new();
    for (dir, generation) in LISTS {
        let dir = game_root.join(dir);
        let path = dir.join("KK_Plugins.Resources.default.xml");
        let xml = match crate::gamefs::read_to_string(&path) {
            Ok(xml) => xml,
            // The read's **own** error kind, and no second query to tell "no directory" from "no
            // file": a new tree read on this path is a new *recorded* question, and an existing OK
            // card has no answer for one (`okLt`, which `reseal` cannot close). `NotFound` and
            // `InvalidData` (an xml that is there and is not UTF-8) are the split that matters here
            // and this gets it for free.
            Err(e) => { tried.push(format!("[{generation} {:?} {}]", e.kind(), path.display())); continue }
        };
        let mut names = std::collections::HashSet::new();
        for tag in xml.split('<').filter(|s| s.starts_with("Shader ")) {
            if let Some((_, rest)) = tag.split_once("Name=\"") {
                if let Some((name, _)) = rest.split_once('"') { names.insert(name.to_ascii_lowercase()); }
            }
        }
        // `names=0` **keeps returning `Some`**, and says so loudly. An xml that parsed to nothing is
        // a parse failure wearing a passing value: with an empty set every ME shader fails the
        // `in-list` test and falls to the tree path, which refuses what it does not find -- and
        // turning it into `None` instead would take the accept-anything exit, i.e. exactly how
        // c03/c09's teeth were switched to a shader no recipe knows. So the behaviour is the safer
        // of the two and the *reading* is what gets fixed.
        let zero = if names.is_empty() { " parse=zero-shader-entries" } else { "" };
        me_shader_list_why(format!("generation={generation} names={} from={}{zero}", names.len(), dir.display()));
        crate::profile::line(format!("ok-extract: me shader list {}", me_shader_list_last_reason()));
        return Some((dir, names));
    }
    me_shader_list_why(format!("no-list tried={} {}", tried.len(), tried.join(" ")));
    crate::profile::line(format!("ok-extract: me shader list {}", me_shader_list_last_reason()));
    None
}

/// **Which generation answered, or which kind of nothing** -- the lookup's own read-out.
///
/// The success side has printed `generation=`/`names=`/`from=<dir>` since `6ac052473`; the failure
/// side printed **nothing**, and `why=no-list` at the call site says only that the caller took the
/// accept-anything exit, not why the lookup came back empty. The kinds need different work: no
/// decomp tree at all, a tree whose xml is missing, an xml that is there and unreadable, and an xml
/// that parsed to zero entries. On the 101 OK cards that exit fires **0 times** (2026-12-08), so
/// this is instrument-first: a 0 that says which kind of 0, before anyone has to ask.
///
/// A label and not a bare `profile::line`, because a line on stderr cannot be asserted in-process;
/// and the line prints *this* string rather than its own copy, so the gate cannot pass while the
/// log says something else. Set by every call of `me_shader_default_list` -- the derive path calls
/// it once per process (its `OnceLock`), so inside an extraction it describes that first call.
fn me_shader_list_why(reason: String) { ME_SHADER_LIST_WHY.with(|c| *c.borrow_mut() = reason); }
pub(crate) fn me_shader_list_last_reason() -> String { ME_SHADER_LIST_WHY.with(|c| c.borrow().clone()) }

/// **Which branch decided a ME shader switch.** `me_shader_registration` has eight exits and the
/// caller only sees `(bool, Option<bool>)`, so "we accepted it because the registration list says
/// so" and "we accepted it because we could not find any list" were the same reading -- and the
/// second one is how c05/c11's eyeline and c03/c09's teeth got switched to a shader no recipe
/// knows, then drew with a generic `UMaterial` (B line, `ok.Debug.DumpParts live`, 2026-12-05).
/// A label, not a `#[track_caller]` station: the branches are all in one function, so what is
/// wanted is which *rule* fired, not which line called it.
fn me_shader_why(label: &'static str) -> &'static str {
    ME_SHADER_WHY.with(|c| c.set(label));
    label
}
pub(crate) fn me_shader_last_reason() -> &'static str { ME_SHADER_WHY.with(std::cell::Cell::get) }

/// **May the shared skin renderer be switched to this name: do we have a program that draws it.**
///
/// Not a third family list. The two families are the tree's own answer to "do we have this program"
/// (`is_kkuts_shader`, `is_kkuss_shader`), so adding a recipe cannot leave this behind, which is how
/// `kkutsitem` came to be refused for months by the hand-written 8-name list this replaced -- a list
/// written to keep `xukmi/SkinPlus` out, i.e. a black list's intent, so it also refused every name
/// nobody had thought of. The two `main_skin` spellings are named because they are the native skin
/// recipe `apply_native_skin_draw_settings` implements, not a family of ours; on the 101 OK cards no
/// card asks for either on body or head (`supported=true` 0 of 4242), so they neither add nor remove
/// behaviour there and keeping them is only "unchanged from before this cut".
///
/// It is deliberately **query-free**: this predicate is what keeps a card that names a shader we do
/// not have from turning `apply_me_shader`'s tree read into a question its own strict open needs
/// (C035, `okLt me-shader xukmi/skinplus`, 2026-12-08). A name that passes here is answered inside
/// `me_shader_registration` by the `kkuss`/`kkuts` branches, which record nothing new for an existing
/// card (`accessories.rs`, the strict guard before the game-loads read).
pub(crate) fn me_shader_skin_recipe_is_ours(shader: &str) -> bool {
    crate::is_kkuts_shader(shader)
        || crate::is_kkuss_shader(shader)
        || shader.eq_ignore_ascii_case("Koikano/main_skin")
        || shader.eq_ignore_ascii_case("Shader Forge/main_skin")
}

/// ME shaders kept at the behaviour that stood before the registration list was read. **Empty, and
/// the principle is why:** a recipe we can draw beats a name we cannot. Lowercase if ever refilled.
///
/// It held `xukmi/eyewplus` and `xukmi/skinplus` for a few hours on 2026-12-07, because B line read
/// the reference's KK loading both for c08 -- so refusing them is "leaving the reference". The
/// measurement took that back: **we have no recipe for either** (`skin_source.rs:1`, the SkinPlus
/// adapter, says "Not yet selected"), so writing the name reproduces nothing and only loses the
/// recipe we do have. On the 101 OK cards, holding `SkinPlus` moved **28 cards' faces**
/// (`material=cf_m_face_00`) from `Shader Forge/main_skin` to `xukmi/SkinPlus`, and B line measured
/// c08's four `EyeWPlus` parts coming out as the generic `Material_N` -- further from the reference
/// than a Forge recipe, not closer. Sizes: `SkinPlus` 28 parts / 28 cards, `EyeWPlus` 6 parts / 2
/// cards (C021 five, C037 one), out of 1564 distinct (card, material, role) and 84/101 cards with any
/// ME shader switch (2026-12-08).
///
/// What is left is the real row, and it is not about fallbacks: **we lack `xukmi/EyeWPlus` and
/// `xukmi/SkinPlus` while the reference draws them.** The numbers above are its size.
pub(crate) const ME_SHADER_HELD: [&str; 0] = [];

/// The MaterialEditor shader bundles the `_rimV` read opens, per generation: KKS ships two spellings
/// (`EC_Shaders` for the EC build, `KKS_Shaders`), KK one. A **named** list because a missing name is
/// silent: with only the KKS two, a KK tree opened no bundle, `rim` stayed `None`, and `None` means
/// "declares no `_rimV`" downstream -- so the gap read as a reading. Asserted by
/// `the_rim_read_opens_all_three_generations_shader_bundles`.
pub(crate) const ME_SHADER_RIM_BUNDLES: [&str; 3] = [
    "KK_Plugins.Resources.EC_Shaders.unity3d",
    "KK_Plugins.Resources.KKS_Shaders.unity3d",
    "KK_Plugins.Resources.KK_Shaders.unity3d",
];
thread_local! {
    static ME_SHADER_WHY: std::cell::Cell<&'static str> = const { std::cell::Cell::new("-") };
    /// Owned, not `&'static str` like the one above: this one carries the paths that were tried.
    static ME_SHADER_LIST_WHY: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

fn me_shader_registration_derive(game_root: &Path, shader: &str) -> (bool, Option<bool>) {
    // The directory travels with the names: the `_rimV` read needs the same generation's bundles,
    // and deriving it again at the use site is how it came to be hardcoded to KKS in the first place.
    static DEFAULT: std::sync::OnceLock<Option<(PathBuf, std::collections::HashSet<String>)>> = std::sync::OnceLock::new();
    static DEFAULT_RIM: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, Option<bool>>>> = std::sync::OnceLock::new();
    static MOD_RESULTS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, (bool, Option<bool>)>>> = std::sync::OnceLock::new();
    let defaults = DEFAULT.get_or_init(|| me_shader_default_list(game_root));
    // The exit that accepts **any** shader name because no registration list resolved. Before
    // 2026-12-07 only the KKS path was built, so this was every KK card (47/47 switches).
    //
    // **It is NOT what opening an OK card without a game takes** -- this comment said so for a day,
    // on a scan of the library's `sources.okidx` that found no `default.xml`, and the measurement
    // refutes it: of the 101 OK cards opened against `X:/NoGame` + the base library, **84 resolve a
    // list** (`me shader list generation=KKS names=41 from=<library>\kks_decomp\plugins\
    // KKS_Plugins\KKS_MaterialEditor`), `why=no-list` **0 lines**, `report_me_shader_list_unavailable`
    // **0 lines**; the other 17 ask nothing. The xml is not on the library's disk and not in its
    // index (both checked), so what serves it is the **card's own pack**: the conversion read it and
    // recorded it, and the list travels with the card. Which makes it a **per-card** property -- a
    // card converted on a machine without the decomp tree does take this exit -- not a library one.
    // Note also that those 84 are KKS cards answered by KKS's 41 entries, and a **KK** card opened
    // against a KKS-built library is gated by those same 41 rather than KK's 23
    // (`Docs/GENERATION_SPLIT_PATHS.md` §4, now measured on the shipping path).
    let Some((me_dir, defaults)) = defaults else {
        me_shader_why("no-list");
        crate::outfit_gaps::report_me_shader_list_unavailable(shader);
        return (true, None);
    };
    if defaults.contains(&shader.to_ascii_lowercase()) {
        me_shader_why("in-list");
        let cache = DEFAULT_RIM.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
        if let Some(&value) = cache.lock().unwrap().get(&shader.to_ascii_lowercase()) { return (true, value); }
        // The rim read follows whichever generation's list answered, not a hardcoded KKS directory:
        // reading KKS's bundles for a KK tree would leave `rim=None` and look like "this shader
        // declares no `_rimV`", which is a different claim from "we looked in the wrong tree".
        let directory = me_dir.clone();
        let mut rim = None;
        // KK's name for this bundle is `KK_Plugins.Resources.KK_Shaders.unity3d` (its ME directory
        // holds `DefaultResources`, `KK_Shaders`, `normal_convert`), and with only the two KKS names
        // here a KK tree opened no bundle at all, so `rim` stayed None -- which downstream means "this
        // shader declares no `_rimV`", a different claim from "we never opened a bundle".
        //
        // **KK's name is landed now that the reference value exists.** It was held for a day because
        // the one part it changes had none: c06's `cf_m_eyeline_kage` (`Shader Forge/main_alpha`, the
        // only `in-list` row of the twelve cards) goes `None` -> `Some(true)`, rim_non_null 31 -> 32,
        // rim_unknown 1 -> 0 -- a shading change landing next to six verified rows would have been
        // attributed to them. B line then read the reference: that shader **declares `_rimV = 0.75`**,
        // with the same column read as a value on `main_skin` (0, 0.4), `main_hair` (0.5) and
        // `main_item` (0) and as absent on `toon_eye*` / `Standard`, 35/35 rows identical to
        // `KKGI1204` (2026-12-07). So the reference agrees that it is declared.
        //
        // **What we carry is the declaration, not the value.** `shader_has_rim: Option<bool>` is all
        // that crosses, and its only consumer wants exactly that: `material_has_rim_property`
        // (`clothes_texture.rs:1118`) feeds `apply_material_editor_remove_rim`, which mirrors ME's
        // RemoveRim -- "does this material declare `_rimV`", then zero it unless the card saved one.
        // The 0.75 itself reaches nothing here, and whether UE's recipes use 0.75 for a material that
        // saved no `_rimV` is a UE-side reading nobody has taken. Its own row, not fixed here;
        // `unity::shader_bundle_property_default` exists so the gate can assert the value we read
        // against the reference's, which a boolean cannot be compared with.
        let mut opened = 0_usize;
        for bundle_name in ME_SHADER_RIM_BUNDLES {
            let Ok(bytes) = crate::gamefs::read(directory.join(bundle_name)) else { continue; };
            opened += 1;
            if let Some(value) = crate::unity::shader_bundle_declares_property(&bytes, shader, "_rimV") {
                rim = Some(value);
                break;
            }
        }
        if opened == 0 {
            crate::profile::line(format!("ok-extract: me shader rim unknown shader={shader} \
                (no shader bundle opened under {}) -- rim is None because nothing was read, \
                not because the shader declares no _rimV", directory.display()));
        }
        cache.lock().unwrap().insert(shader.to_ascii_lowercase(), rim);
        return (true, rim);
    }
    // xukmi's studio item shaders are drawn as the Shader Forge family they replace (translucent, `_alpha`, see
    // `shader_family`): no Vanilla+ program or zipmod is needed. An OK card opens with only the zipmods its items use,
    // so the shader mod was never found and a 0.6 hair-shadow overlay stayed on the opaque item shader (black forehead).
    // This branch sits **after** the list check and **before** the tree path, so a registration list
    // that does not name `KKUSS` cannot refuse it: our own program draws it, which is why c03's
    // eyeline and c12's shoes are a stated exclusion (we are more complete than the reference, whose
    // KK could not load the package) and not a defect.
    if crate::is_kkuss_shader(shader) {
        me_shader_why("kkuss");
        return (true, Some(shader.eq_ignore_ascii_case("kkuss")));
    }
    if crate::is_kkuts_shader(shader) {
        me_shader_why("kkuts");
        // KKUTS is drawn by our own program, but only where the game's MaterialEditor really loaded it
        // (me_shader_game_loads: in a tree carrying both KKSUTS and the KK-era KKUTS it does not, and the materials keep
        // their prefab shaders; C054's shoes, C037's coat, C040's hair, 2026-12-01).
        let drawn = (true, Some(crate::is_kkuts_hair_shader(shader)));
        let question = shader.to_ascii_lowercase();
        if let Some(found) = crate::tree_answers::lookup::<(bool, Option<bool>)>("me-shader", question.as_bytes()) { return found; }
        // An OK card made before this answer was recorded opens as it always did (no gap, no tree read).
        if crate::okstrict::active().is_some() && !crate::tree_answers::recording() { return drawn; }
        let found = if std::env::var("OK_ME_SHADER_LOADS").ok().as_deref() == Some("0") { drawn } else {
            match crate::okstrict::scanning(|| me_shader_game_loads(game_root, shader)) { Some(false) => (false, None), _ => drawn }
        };
        crate::tree_answers::record("me-shader", question.as_bytes(), &found);
        return found;
    }
    if shader.to_ascii_lowercase().starts_with("xukmi/") && (shader_family(shader).contains("main_item_studio") || xukmi_forge_stand_in(shader, "").is_some()) {
        me_shader_why("xukmi-standin");
        return (true, None);
    }
    // **The hold list, empty by decision.** Reading the generation's list refuses eleven switches on
    // the twelve KK cards. Six are verified: B line measured the reference's KK failing to load the
    // shader for c03/c09's teeth and c05/c11's eyeline, so those keep the prefab Forge recipe and
    // match. The other five are c08's -- four `xukmi/EyeWPlus` and one `xukmi/SkinPlus` -- and the
    // reference's log has **zero** load failures for either, so the reference drew them and refusing
    // them is "leaving the reference". Both were held for that reason, for a few hours.
    //
    // The measurement took it back, and the principle it leaves is at `ME_SHADER_HELD`: **a recipe we
    // can draw beats a name we cannot.** We have neither shader, so writing its name reproduces
    // nothing and loses the recipe we have -- 28 of the 101 OK cards' faces left
    // `Shader Forge/main_skin` for it, and c08's four `EyeWPlus` parts came out as the generic
    // `Material_N` (B line). The row that remains is the functional gap, with its size, not a choice
    // of fallback.
    //
    // Still a named list rather than a predicate, so refilling it has to be a decision; the gate
    // asserts it is empty and says why.
    if ME_SHADER_HELD.contains(&shader.to_ascii_lowercase().as_str()) {
        me_shader_why("held-pending-reference");
        crate::profile::line(format!("ok-extract: me shader held shader={shader} \
            (accepted as before 2026-12-07; the reference side's material for it is not read yet)"));
        return (true, None);
    }
    // An OK card's answer (tree_answers.rs): no manifest of the tree is read.
    let question = shader.to_ascii_lowercase();
    if let Some(found) = crate::tree_answers::lookup::<(bool, Option<bool>)>("me-shader", question.as_bytes()) { me_shader_why("card-answer"); return found; }
    if crate::tree_answers::unanswered("me-shader", question.as_bytes()) { me_shader_why("unanswered"); return (false, None); }
    me_shader_why("tree");
    crate::okstrict::scanning(|| me_shader_registration_in_tree(game_root, shader, &MOD_RESULTS))
}

/// Whether Sideloader would hand this archive to the installation's generation: its manifest's `<game>` list through
/// `mods::manifest_games_allow`, which holds the only copy of the spellings (`mods.rs:39-54`: an empty list means
/// "any game", and a missing spelling reads as "this archive is for the other game"). An archive with no readable
/// manifest is not excluded -- not being able to tell is not an answer.
///
/// It exists so the two consumers of `me_manifest_sections` ask the same question of the same archive: the sections
/// list has a generation dimension only for *which manifest child* it reads, so `<game>` has to be asked per
/// archive, in one place, by both.
pub(crate) fn zipmod_for_game(zip: &Path, kk: bool) -> bool {
    let Some(bytes) = crate::mods::zipmod_file_suffix(zip, "manifest.xml") else { return true; };
    let manifest = String::from_utf8_lossy(&bytes);
    let games: Vec<String> = manifest.split("<game>").skip(1)
        .filter_map(|rest| rest.split_once("</game>").map(|(v, _)| v.trim().to_string()))
        .filter(|g| !g.is_empty()).collect();
    let games: Vec<&str> = games.iter().map(String::as_str).collect();
    crate::mods::manifest_games_allow(&games, kk)
}

/// `me_shader_registration` for a shader MaterialEditor's own resources do not declare: the tree's manifests.
pub(crate) fn me_shader_registration_in_tree(game_root: &Path, shader: &str,
    results: &std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, (bool, Option<bool>)>>>) -> (bool, Option<bool>) {
    let results = results.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    // Which mods are readable depends on the root and on the zipmods the fallback serves (an OK card conversion adds
    // the ones the card uses unnamed and retries): a result found for one view is not an answer for another.
    let key = format!("{}\n{}\n{}", crate::gamefs::normalize(game_root), crate::gamefs::fallback_identity(), shader.to_ascii_lowercase());
    // A cache hit used to return without touching the label, leaving whatever the caller set
    // (`tree`) -- so three of the eleven refusals read `why=tree` and could not be told from a
    // first-time tree read that fell through every branch without labelling itself. (Those eleven
    // are the 2026-12-07 reading of the twelve cards, when all eleven were refused; five of them
    // are held above since the reference reading, so the refusals are six. The three is a record of
    // what the unlabelled cache hit looked like, not a current count.)
    if let Some(&found) = results.lock().unwrap().get(&key) { me_shader_why("tree-cached"); return found; }
    // A registration the game's MaterialEditor cannot load leaves the prefab shader (me_shader_game_loads).
    if std::env::var("OK_ME_SHADER_LOADS").ok().as_deref() != Some("0") && me_shader_game_loads(game_root, shader) == Some(false) {
        me_shader_why("tree-game-loads-false");
        results.lock().unwrap().insert(key, (false, None));
        return (false, None);
    }
    // MaterialEditorPlugin.LoadXML reads only MaterialEditor and
    // KKS_MaterialEditor manifest children. A KK_MaterialEditor section may
    // contain a perfectly valid D3D shader but is ignored by the KKS plugin.
    let wanted = format!("Name=\"{shader}\"");
    // The `<game>` dimension the sibling consumer of this same list already has
    // (`me_shader_registrations`, which Sideloader-skips an archive meant for the other generation). The list
    // itself carries only *which manifest child* to read per generation (`me_manifest_sections`'s `tags`), not
    // the archive's own `<game>`, so without this line an archive for the other game could make a name `usable`
    // here while the loaded-shader consumer never saw a registration at all: two answers for one input,
    // disagreeing by construction. One predicate for both, so there is one copy.
    let kk = crate::is_kk_installation(game_root);
    for (zip, section) in me_manifest_sections(game_root).iter() {
        let zip = zip.as_path();
        if !zipmod_for_game(zip, kk) { continue; }
        let Some(at) = section.find(&wanted) else { continue; };
        let Some(start) = section[..at].rfind("<Shader ") else { continue; };
        let Some(end) = section[at..].find('>') else { continue; };
        let tag = &section[start..at + end];
        let Some((_, tail)) = tag.split_once("AssetBundle=\"") else { continue; };
        let Some((bundle_name, _)) = tail.split_once('"') else { continue; };
        let Some(bundle) = crate::mods::zipmod_bundle_named(&zip, bundle_name) else { continue; };
        // Migrate nested-table registrations for the Vanilla+ families the UE side has its own program
        // for -- `XUKMI_WITH_UE_PROGRAM`, which the gate keeps equal to the names that file compares
        // against. Spelling the condition from that list instead of by hand is the point: the hand-written
        // one refused `xukmi/EyeWPlus` for months after UE grew its program (measured 2026-12-11).
        // The rest still need their own UE programs before replacing the established preview shader path.
        let usable=if XUKMI_WITH_UE_PROGRAM.iter().any(|n|shader.eq_ignore_ascii_case(n)) {
            crate::unity::shader_bundle_has_dxbc(&bundle,shader)
        } else if shader.to_ascii_lowercase().starts_with("xukmi/") { false } else {crate::unity::shader_bundle_has_legacy_dxbc(&bundle,shader)};
        // **What adding a name to the list would actually buy.** The `false` arm above is a blanket
        // refusal, so for a `xukmi/*` outside the list the real question -- does this bundle carry a
        // program we could use? -- is never asked, and a reader cannot tell "we refused it" from "there
        // was nothing to take". The bundle here comes from the zipmod that registered the name
        // (`zipmod_bundle_named`), which is the same source a shader dump reads, so these two values say
        // whether a one-line list addition is enough or whether `usable` would still refuse it.
        if shader.to_ascii_lowercase().starts_with("xukmi/") {
            crate::profile::line(format!(
                "ok-extract: XUKMIUSABLE shader={shader} in_list={} usable={usable} \
                 would_dxbc={} would_legacy_dxbc={} bundle={bundle_name} zip={}",
                XUKMI_WITH_UE_PROGRAM.iter().any(|n|shader.eq_ignore_ascii_case(n)),
                crate::unity::shader_bundle_has_dxbc(&bundle,shader),
                crate::unity::shader_bundle_has_legacy_dxbc(&bundle,shader),
                zip.file_name().map_or_else(|| "-".into(), |n| n.to_string_lossy().to_string())));
        }
        if usable {
            me_shader_why("tree-usable");
            let found = (true, crate::unity::shader_bundle_declares_property(&bundle, shader, "_rimV"));
            results.lock().unwrap().insert(key, found);
            return found;
        }
    }
    // Every `xukmi/*` but MainItemPlus is refused here (`usable=false` above), and anything no
    // installed zipmod registers with a legacy DXBC falls out here too: the prefab shader is kept.
    me_shader_why("tree-no-usable-registration");
    results.lock().unwrap().insert(key, (false, None));
    (false, None)
}

/// Whether the game's MaterialEditor ends up with a usable Shader for `shader` from the mods tree's registrations:
/// Some(false) only where its loading provably yields null (MaterialAPI.SetShader then logs "Could not load shader:"
/// and the material keeps its prefab shader), None where this cannot be told (then the caller's answer stands).
///
/// MaterialEditorPlugin.LoadXML walks Sideloader.Manifests (one archive per GUID, archives meant for another game
/// skipped, in GUID order) and, for every `<Shader Name=...>`, Object.Destroy()s the Shader an earlier registration of
/// that name loaded before loading its own. Without an `Asset` attribute LoadShader asks Sideloader for the name in the
/// registration's AssetBundle path: the first archive shipping that path whose bundle container holds the name
/// (BundleManager.TryGetObjectFromName, AssetBundle.Contains: the asset's path or file name, not the Shader's own name).
/// So the last registration decides, and it is null when
///   - no bundle at its path holds the name (`[GF] Liquid Shader`: its container has `.../liquid.shader`, never
///     "Unlit/SpecialFX/Liquid"), or
///   - an earlier registration resolved to that same asset: it was destroyed and LoadAsset hands the destroyed object
///     back (`[nHaruka] KKSUTS` and `[Pizdatyi] KKUTS` both register KKUTS at `chara/kkuts.unity3d`; GUID KKUTS sorts
///     after KKSUTS, its lookup finds KKSUTS's bundle first, the one just destroyed, 2026-12-01).
/// Checked against the game's own LoadedShaders (GamePoseProbe CardSweep `me-shaders.tsv`, test
/// `me_shader_table_vs_game`). Not modelled (None): registrations with an `Asset` prefab, a bundle whose container
/// cannot be read, and archives that ship the same bundle path without registering the name.
pub(crate) fn me_shader_game_loads(game_root: &Path, shader: &str) -> Option<bool> {
    let regs = me_shader_registrations(game_root, shader);
    if regs.is_empty() { return None; }
    // The asset a registration resolves to: (archive, bundle path, container path); None = null; Err = cannot tell.
    let resolve = |r: &MeRegistration| -> Result<Option<(PathBuf, String, String)>, ()> {
        if r.asset || r.bundle.is_empty() || r.bundle.starts_with("Resources.") { return Err(()); }
        let path = r.bundle.replace('\\', "/").to_ascii_lowercase();
        let mut read = false;
        for other in regs.iter() {
            let Some(bytes) = crate::mods::zipmod_bundle_named(&other.zip, &r.bundle) else { continue; };
            read = true;
            let shaders = crate::unity::shader_bundle_container_shaders(&bytes);
            if shaders.is_empty() { return Err(()); }
            let name = shader.to_ascii_lowercase();
            let hit = shaders.iter().map(|(p, _)| p).find(|p| {
                let p = p.replace('\\', "/").to_ascii_lowercase();
                let leaf = p.rsplit('/').next().unwrap_or(&p).to_string();
                let stem = leaf.rsplit_once('.').map_or(leaf.clone(), |(s, _)| s.to_string());
                p == name || leaf == name || stem == name
            });
            if let Some(hit) = hit { return Ok(Some((other.zip.clone(), path, hit.to_ascii_lowercase()))); }
        }
        // No bundle at that path could be read: cannot tell, not null.
        if read { Ok(None) } else { Err(()) }
    };
    let last = regs.last()?;
    // Bundles not readable here (an original card opened from the OK base library, whose shared mods carry only their
    // manifests): an earlier archive registering this name at the same bundle path ships it there, so the lookup for
    // the last registration finds that one first, the shader just destroyed.
    let earlier_same_path = || regs[..regs.len() - 1].iter().any(|e| !e.asset && e.zip != last.zip
        && e.bundle.replace('\\', "/").eq_ignore_ascii_case(&last.bundle.replace('\\', "/")));
    let Ok(found) = resolve(last) else { return (!last.asset && earlier_same_path()).then_some(false); };
    let Some(found) = found else { return Some(false); };
    for earlier in &regs[..regs.len() - 1] {
        if resolve(earlier) == Ok(Some(found.clone())) { return Some(false); }
    }
    Some(true)
}

/// One `<Shader Name=...>` registration of the mods tree's MaterialEditor manifest sections: its archive, and the
/// element's whole text (`block`, the tag through its `</Shader>`) for the properties it declares.
pub(crate) struct MeRegistration { guid: String, version: crate::mods::ParsedModVersion, zip: PathBuf, bundle: String, asset: bool, block: String }

/// The Maker's registered MaterialEditor manifest sections, with the same per-GUID
/// version and game selection as the shader loader.
pub(crate) fn me_maker_manifest_sections(game_root: &Path) -> Vec<String> {
    let kk=crate::is_kk_installation(game_root);
    let sections=me_manifest_sections(game_root);
    let mut selected=Vec::new();
    for (zip,xml) in sections.iter() {
        if !zipmod_for_game(zip,kk){continue;}
        let Some(bytes)=crate::mods::zipmod_file_suffix(zip,"manifest.xml") else{continue;};
        let Ok(text)=std::str::from_utf8(&bytes) else{continue;};
        let Ok(manifest)=roxmltree::Document::parse(text) else{continue;};
        let get=|tag|manifest.root_element().children().find(|node|node.has_tag_name(tag)).and_then(|node|node.text()).map(str::trim);
        let Some(guid)=get("guid") else{continue;};
        let version=crate::mods::parse_manifest_version(get("version").unwrap_or_default());
        selected.push((guid.to_ascii_lowercase(),version,zip,xml));
    }
    selected.sort_by(|a,b|a.0.cmp(&b.0).then_with(||b.1.cmp(&a.1)).then_with(||
        b.2.file_name().map_or(0,|name|name.len()).cmp(&a.2.file_name().map_or(0,|name|name.len()))));
    selected.dedup_by(|later,first|later.0==first.0);
    selected.into_iter().map(|(_,_,_,xml)|xml.clone()).collect()
}

/// The registrations of `shader` in the order MaterialEditorPlugin.LoadXML runs them: one archive per GUID (the
/// highest version, then the longer file name: Sideloader's tie-break), archives meant for another game skipped, GUID
/// order. The last one is the one that stands, both for the loaded Shader (`me_shader_game_loads`) and for its
/// properties (`me_shader_xml_defaults`: LoadXML gives every registration a new XMLShaderProperties table).
pub(crate) fn me_shader_registrations(game_root: &Path, shader: &str) -> Vec<MeRegistration> {
    let kk = crate::is_kk_installation(game_root);
    let wanted = format!("Name=\"{shader}\"");
    let mut regs = Vec::new();
    for (zip, section) in me_manifest_sections(game_root).iter() {
        let mut rest = section.as_str();
        while let Some(at) = rest.find(&wanted) {
            let tag_start = rest[..at].rfind("<Shader ");
            let tag_end = rest[at..].find('>').map(|e| at + e);
            let (Some(s), Some(e)) = (tag_start, tag_end) else { break; };
            let tag = &rest[s..e];
            let attr = |name: &str| tag.split_once(&format!(" {name}=\"")).and_then(|(_, t)| t.split_once('"')).map(|(v, _)| v.to_string());
            let manifest = crate::mods::zipmod_file_suffix(zip, "manifest.xml").map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
            let tag_text = |t: &str| manifest.split(&format!("<{t}>")).skip(1).filter_map(|r| r.split_once(&format!("</{t}>")).map(|(v, _)| v.trim().to_string())).collect::<Vec<_>>();
            // Sideloader skips an archive whose <game> list names none of its games (PlatformNotSupportedException).
            // Through `zipmod_for_game`, so this is `mods::manifest_games_allow`'s single copy of the spellings and
            // not a fifth hand-written list: the one here held only the three Sunshine spellings *and* applied them
            // under `!kk`, so on a Koikatsu 1 tree nothing was ever skipped and a Sunshine-only archive's
            // registration counted (the asymmetry, not the spellings, is what a KK card feels).
            let skipped = !zipmod_for_game(zip, kk);
            if let (false, Some(guid)) = (skipped, tag_text("guid").into_iter().next()) {
                let version = crate::mods::parse_manifest_version(&tag_text("version").into_iter().next().unwrap_or_default());
                // The element through its `</Shader>` (a self-closed tag declares no properties).
                let block = if rest[..e].ends_with('/') { rest[s..=e].to_string() } else {
                    rest[e..].find("</Shader>").map_or_else(|| rest[s..=e].to_string(), |end| rest[s..e + end + "</Shader>".len()].to_string())
                };
                regs.push(MeRegistration { guid, version, zip: zip.clone(), bundle: attr("AssetBundle").unwrap_or_default(),
                    asset: attr("Asset").is_some_and(|a| !a.is_empty()), block });
            }
            rest = &rest[e..];
        }
    }
    if std::env::var_os("OK_ME_LOADS_TRACE").is_some() {
        eprintln!("ok-extract: me_shader_game_loads {shader}: sections={} registrations={:?}", me_manifest_sections(game_root).len(),
            regs.iter().map(|r| (&r.guid, r.zip.display().to_string())).collect::<Vec<_>>());
    }
    // One archive per GUID: the highest version, then the longer file name (Sideloader's tie-break).
    regs.sort_by(|a, b| a.guid.to_lowercase().cmp(&b.guid.to_lowercase()).then_with(|| a.guid.cmp(&b.guid))
        .then_with(|| b.version.cmp(&a.version))
        .then_with(|| b.zip.file_name().map_or(0, |n| n.len()).cmp(&a.zip.file_name().map_or(0, |n| n.len()))));
    regs.dedup_by(|later, first| later.guid.eq_ignore_ascii_case(&first.guid));
    regs
}

/// What MaterialAPI.SetShader (KK `MaterialAPI.cs:604-671`) writes right after it switches a material to `shader`:
/// every `<Property>` of the shader's XMLShaderProperties table with a non-empty `DefaultValue`, `SetFloat` /
/// `SetColor` / `SetTexture` / `SetKeyword` by its `Type`. The table is the last registration's (LoadXML replaces it per
/// registration, `MaterialEditorPlugin.cs:361-426`). The card's own ME floats and colours are applied after it, so a
/// card value still wins; a value the card's draw settings wrote before it does not (c12's `_SpecularPower`: the game
/// reads 0, the XML default, ledger 一之二百六十二).
/// Floats and colours only: a Texture default is a bundle asset and a Keyword a shader keyword, neither modelled; they
/// are counted in the third field and named in a line. Colours parse as `Extensions.ToColor` (KK) does: `r,g,b[,a]`,
/// alpha 1 when not given, white when it does not parse. Keys keep the XML's case with a leading `_`, as SetFloat asks
/// for `"_" + name`.
pub(crate) type MeShaderDefaults = (Vec<(String, f32)>, Vec<(String, [f32; 4])>, u32);

pub(crate) fn me_shader_defaults_from_block(block: &str) -> MeShaderDefaults {
    let (mut floats, mut colors, mut skipped) = (Vec::new(), Vec::new(), 0u32);
    for tag in block.split("<Property ").skip(1) {
        let tag = tag.split_once('>').map_or(tag, |(t, _)| t);
        let attr = |name: &str| tag.split_once(&format!("{name}=\"")).filter(|(before, _)| before.is_empty() || before.ends_with(char::is_whitespace))
            .and_then(|(_, t)| t.split_once('"')).map(|(v, _)| v.to_string());
        let (Some(name), Some(kind), Some(value)) = (attr("Name"), attr("Type"), attr("DefaultValue")) else { continue; };
        if value.is_empty() { continue; }
        let key = format!("_{name}");
        match kind.as_str() {
            "Float" => match value.trim().parse::<f32>() {
                Ok(v) => floats.push((key, v)),
                Err(_) => { skipped += 1; eprintln!("ok-extract: me xml default {key}={value:?} is not a float, not applied"); }
            },
            "Color" => {
                let parts: Vec<&str> = value.split(',').collect();
                let num = |i: usize| parts.get(i).and_then(|p| p.trim().parse::<f32>().ok());
                let color = match (value.len() >= 3, num(0), num(1), num(2)) {
                    (true, Some(r), Some(g), Some(b)) => [r, g, b, if parts.len() == 4 { num(3).unwrap_or(1.) } else { 1. }],
                    _ => [1.; 4],
                };
                colors.push((key, color));
            }
            _ => skipped += 1,
        }
    }
    (floats, colors, skipped)
}

/// `me_shader_defaults_from_block` of the registration that stands for `shader`; None when the tree registers none
/// (MaterialEditor's own resources are not read here). An OK card answers it itself ("me-shader-defaults"); one
/// converted before that answer was recorded opens as it always did, without the defaults (no gap, no tree read).
pub(crate) fn me_shader_xml_defaults(game_root: &Path, shader: &str) -> Option<MeShaderDefaults> {
    let question = shader.to_ascii_lowercase();
    if let Some(found) = crate::tree_answers::lookup::<Option<MeShaderDefaults>>("me-shader-defaults", question.as_bytes()) { return found; }
    if crate::okstrict::active().is_some() && !crate::tree_answers::recording() { return None; }
    // Per tree view, as me_shader_registration_in_tree keeps its answers: the registrations read every matching
    // archive's manifest again.
    static MEMO: std::sync::Mutex<Option<std::collections::HashMap<String, Option<MeShaderDefaults>>>> = std::sync::Mutex::new(None);
    let key = format!("{}\n{}\n{question}", crate::gamefs::normalize(game_root), crate::gamefs::fallback_identity());
    let hit = MEMO.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(&key).cloned());
    let found = match hit {
        Some(found) => found,
        None => {
            let found = crate::okstrict::scanning(|| me_shader_registrations(game_root, shader).last().map(|r| me_shader_defaults_from_block(&r.block)));
            MEMO.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).insert(key, found.clone());
            found
        }
    };
    crate::tree_answers::record("me-shader-defaults", question.as_bytes(), &found);
    found
}

/// Apply `me_shader_xml_defaults` to a material MaterialEditor just switched to `shader`, replacing a key of any case
/// with the XML's. Returns how many were written.
pub(crate) fn apply_me_shader_xml_defaults(defaults: &MeShaderDefaults, mat: &mut crate::unity::MeshMaterial) -> usize {
    for (key, value) in &defaults.0 {
        // The other writer that can land after `extract.rs`'s own self-report: see `LATE_WRITE_KEYS`. The 12 KK
        // reference cards' bodies take this path (the switch to KKUTS), so if the XML names a line-pass key, this
        // is where our self-reported value stops being the delivered one.
        let was = mat.floats.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| *v);
        crate::profile::late_write("me_xml_defaults", "", &mat.name, key, was, *value);
        mat.floats.retain(|k, _| !k.eq_ignore_ascii_case(key));
        mat.floats.insert(key.clone(), *value);
    }
    for (key, value) in &defaults.1 {
        // The other colour writer, for the same reason as the float one above: a shader switch's XML defaults
        // land after everything we computed, and `_1st/_2nd_ShadeColor` are exactly what it writes.
        let was = mat.colors.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| *v);
        crate::profile::late_write_color("me_xml_defaults", "", &mat.name, key, was, *value);
        mat.colors.retain(|k, _| !k.eq_ignore_ascii_case(key));
        mat.colors.insert(key.clone(), *value);
    }
    defaults.0.len() + defaults.1.len()
}

/// The MaterialEditor / KKS_MaterialEditor (and KK_MaterialEditor when backed by a KK installation) manifest sections
/// of the mods tree, in zip order. Built once per tree view (root, fallback, zip list): every shader a card asks for
/// used to read all ~7000 manifests again (~1 s cold).
pub(crate) fn me_manifest_sections(game_root: &Path) -> std::sync::Arc<Vec<(PathBuf, String)>> {
    use std::sync::{Arc, Mutex};
    static MEMO: Mutex<Vec<(String, Arc<Vec<(PathBuf, String)>>)>> = Mutex::new(Vec::new());
    let kk = crate::is_kk_installation(game_root);
    let mods = game_root.join("mods");
    let key = format!("{}|{}|{:016x}|{}|kk={kk}", crate::gamefs::normalize(game_root), crate::gamefs::fallback_identity(),
        crate::list::zip_list_sig(&mods), crate::oklib::mounted_pack_mods_identity());
    if let Some((_, hit)) = MEMO.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, _)| *k == key) { return hit.clone(); }
    let zips = crate::mods::all_zipmods(&mods);
    // One archive's section. An archive the active library records cannot change, so its answer is kept by path
    // (no per-archive validation): a card pack's view then only reads the few archives it adds.
    fn section(zip: &Path, kk: bool) -> Option<String> {let _spot=crate::profile::spot("me_section");
        let bytes = crate::mods::zipmod_file_suffix(zip, "manifest.xml")?;
        let xml = std::str::from_utf8(&bytes).ok()?;
        let tags: &[&str] = if kk {
            &["MaterialEditor", "KK_MaterialEditor", "KKS_MaterialEditor"]
        } else {
            &["MaterialEditor", "KKS_MaterialEditor"]
        };
        tags.iter().find_map(|name| {
            let (_, tail) = xml.split_once(&format!("<{name}>"))?;
            Some(tail.split_once(&format!("</{name}>"))?.0.to_string())
        })
    }
    static RECORDED_KKS: Mutex<Option<std::collections::HashMap<PathBuf, Option<String>>>> = Mutex::new(None);
    static RECORDED_KK: Mutex<Option<std::collections::HashMap<PathBuf, Option<String>>>> = Mutex::new(None);
    let (recorded_slot, scan_name) = if kk { (&RECORDED_KK, "me-sections-kk-v1") } else { (&RECORDED_KKS, "me-sections-v1") };
    let recorded = crate::gamefs::library_records_zips(&zips);
    if profile_enabled() {
        eprintln!("ok-extract: me sections view zips={} recorded={} known={} first={:?}", zips.len(), recorded.iter().filter(|r| **r).count(),
            recorded_slot.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map_or(0, |m| m.len()), zips.first());
    }
    let known: Vec<Option<Option<String>>> = {
        let mut map = recorded_slot.lock().unwrap_or_else(|e| e.into_inner());
        // The previous process's answers for this library (oklib::library_scan_load).
        if map.is_none() { *map = crate::oklib::library_scan_load::<std::collections::HashMap<PathBuf, Option<String>>>(scan_name); }
        zips.iter().zip(&recorded).map(|(z, r)| if *r { map.as_ref().and_then(|m| m.get(z).cloned()) } else { None }).collect()
    };
    let fresh_recorded = recorded.iter().zip(&known).any(|(r, k)| *r && k.is_none());
    let rows: Vec<Option<(PathBuf, String)>> = {
        use rayon::prelude::*;
        let fresh: Vec<Option<String>> = crate::oklib::pack_parallel(|| zips.par_iter().zip(known.par_iter()).map(|(zip, known)| match known {
            Some(answer) => answer.clone(),
            None => section(zip, kk),
        }).collect());
        let mut map = recorded_slot.lock().unwrap_or_else(|e| e.into_inner());
        let map = map.get_or_insert_with(Default::default);
        for ((zip, r), answer) in zips.iter().zip(&recorded).zip(&fresh) { if *r { map.entry(zip.clone()).or_insert_with(|| answer.clone()); } }
        if fresh_recorded { crate::oklib::library_scan_save(scan_name, &*map); }
        zips.iter().zip(fresh).map(|(z, a)| a.map(|a| (z.clone(), a))).collect()
    };
    let out = Arc::new(rows.into_iter().flatten().collect::<Vec<_>>());
    let mut memo = MEMO.lock().unwrap_or_else(|e| e.into_inner());
    memo.retain(|(k, _)| *k != key);
    if memo.len() >= 8 { memo.remove(0); }
    memo.push((key, out.clone()));
    out
}

pub(crate) fn me_shader_registered(game_root: &Path, shader: &str) -> bool {
    me_shader_registration(game_root, shader).0
}

/// The Shader Forge clothes shader a xukmi Vanilla+ one replaces, drawn by its program: their blend state and alpha follow
/// it (`shader_family`). Without it a Material Editor switch to xukmi/MainAlphaPlus was dropped and the garment stayed
/// opaque (2026-11-12, extra.png's skin-tight suit: its top drew its whole texture, its lower half none).
/// The eye-white shaders, by name. **Keep this equal to the names UE's `OKRuntimeSharedMaterialIsEyeWhite`
/// answers true for** (`KKRuntimeSharedMaterial.cpp:782` over `KoikanoEyeWhite`, `ForgeEyeWhite`,
/// `ForgeEyeWhiteLod`, `KKUTSEyeWhite`, `XukmiEyeWhite`; the name→recipe lines are `:307`, `:310`, `:318`).
/// Spelled out rather than matched by substring: a count -- or a gate -- is only as good as its pattern,
/// and "contains eyew" would also take a mod's `my_eyewear` (2026-12-12).
pub(crate) const EYE_WHITE_SHADERS: &[&str] = &[
    "shader forge/toon_eyew_lod0", "shader forge/toon_eyew",
    "xukmi/eyewplus", "kkutseyew", "koikano/main_eyew",
];
pub(crate) fn is_eye_white_shader(shader: &str) -> bool {
    EYE_WHITE_SHADERS.iter().any(|n| shader.eq_ignore_ascii_case(n))
}
pub(crate) fn xukmi_forge_stand_in(shader: &str, was: &str) -> Option<&'static str> {
    if !shader.to_ascii_lowercase().starts_with("xukmi/") { return None; }
    // **A stand-in must not move the part out of its family.** `xukmi/MainAlphaPlus` on c07 sits on
    // `cf_m_sirome_00`, whose prefab shader is `Shader Forge/toon_eyew_lod0`; standing in with the
    // generic `main_alpha` took the part out of the eye-white family, which costs two things at once:
    // UE's `IsEyeWhite` no longer recognises it (so the "eye white draws before the iris" ordering fix
    // stops applying to it) and the eye-white program's own shading is gone. Keeping the eye-white
    // shader it replaces preserves both, and leaves UE's list meaning what it says (2026-12-12).
    // **Off switch, default on (= the behaviour since 2026-12-12).** `OK_EYEWHITE_STANDIN=0` restores the
    // generic `main_alpha` stand-in, so a measurement can tell this cut apart from the ones it shipped with
    // instead of building a cherry-pick: on c07 the two differ in shading (B measured the eye white seen
    // through the fringe going 194,189,172 -> 217,214,205 against the original's 187,184,171), while their
    // clip is equivalent there (that texture is a=1.0 everywhere).
    if is_eye_white_shader(was) && std::env::var("OK_EYEWHITE_STANDIN").ok().as_deref() != Some("0") {
        return Some("Shader Forge/toon_eyew_lod0");
    }
    match shader_family(shader).as_str() {
        "shader forge/main_alpha" => Some("Shader Forge/main_alpha"),
        "shader forge/main_opaque" => Some("Shader Forge/main_opaque"),
        _ => None,
    }
}

pub(crate) fn apply_me_shader(
    game_root: &Path,
    overrides: Option<&crate::card::MeShaderMap>,
    outfit: i32,
    role: &str,
    property: Option<&str>,
    mesh: &mut ExtractedMesh,
) {let _spot=crate::profile::spot("apply_me_shader");
    // **Every exit of this funnel says why, unconditionally.** `me shader switch` below prints whenever a
    // request was found (either answer), and the skin path prints its own `me shader ask` -- so the only
    // thing that was ever silent is *not switching*, which is the half that matters: the B line's table
    // (2026-12-12) found three slots where the original switched and we did not, or the reverse, and on the
    // eye-line / brow / eye-white path there was not one line to grep. A switch that does not happen leaves
    // no trace in the picture either, so this is the instrument for a silence, and silences cannot be put
    // behind a variable -- with one off, "it did not print" and "it did not happen" are the same reading.
    let say = |why: &str, material: &str| crate::profile::line(format!(
        "ok-extract: me shader ask role={role} part={} material={material} want=- supported=- why={why}",
        mesh.name));
    let Some(ot) = me_object_type(role) else { say("no-object-type", "-"); return; };
    let Some(slot) = me_slot(role, property) else { say("no-slot", "-"); return; };
    let material_name = mesh.mat.as_ref().map(|m| m.name.clone());
    let Some(material) = mesh.mat.as_mut() else { say("no-material", "-"); return; };
    let key = (ot, crate::material_editor::me_coordinate(ot, outfit), slot, crate::card::me_mat_key(&material.name));
    if overrides.is_none_or(|map| !map.contains_key(&key)) {
        let name = material_name.unwrap_or_else(|| "-".to_owned());
        // **What the card wrote, beside what we asked for.** `key=` alone says what we looked up, so a miss
        // reads as "the card has nothing for this material" when it can equally mean "the card wrote it
        // under another slot or coordinate". These are every record the card holds for this material, with
        // its own slot and coordinate -- the container-contents rule applied to a map lookup. Measured over
        // six KK cards: of 305 ME shader records, the 20 in the character family are all at slot 0, so this
        // prints an empty list on that corpus and would have printed the gap on a card that differs.
        let elsewhere: Vec<String> = overrides.map_or_else(Vec::new, |map| map.keys()
            .filter(|(k_ot, _, _, k_mat)| *k_ot == ot && *k_mat == key.3)
            .map(|(_, coord, slot, _)| format!("coord{coord}/slot{slot}"))
            .collect());
        crate::profile::line(format!(
            "ok-extract: me shader ask why=no-request role={role} part={} material={name} want=- \
             supported=- key=({ot},{},{slot}) card_records_for_this_material={elsewhere:?}",
            mesh.name, crate::material_editor::me_coordinate(ot, outfit)));
    }
    if let Some((shader, queue)) = overrides.and_then(|map| map.get(&key)) {
        // MaterialAPI.SetShader returns false when the requested shader is not
        // in LoadedShaders. Its subsequent SetRenderQueue still runs.
        let was = material.shader.clone();
        let (registered, has_rim) = if shader.is_empty() { me_shader_why("empty"); (false, None) }
            else { me_shader_registration(game_root, shader) };
        if registered {
            material.shader = xukmi_forge_stand_in(shader, &was).map_or_else(|| shader.clone(), str::to_owned);
            // The previous Shader declaration no longer applies after
            // MaterialAPI.SetShader, including when its answer was false.
            material.shader_has_rim = has_rim;
            // **Measurement arm, off by default** (OK_ME_SWITCH_XML_DEFAULTS=1): the game's SetShader also writes the
            // shader's XML defaults on every other switch (eyes, eyelines, ...), which only the body and face get here
            // (apply_me_body_xml_defaults). Whether doing it brings the picture closer to the original is what the arm
            // answers (ledger 264-150); it is not the fix. Before the card's ME floats, as in the game.
            // The body and face materials are left to apply_me_body_xml_defaults, so the arm moves only the others.
            // **What the requested shader DECLARES for the three values that decide depth.** The material carries
        // `_Alpha` but not the two `_AlphaOption*`, so when a reading says "absent on the material" the shader's
        // declared default is the value in force -- and "invisible but still occluding" needs `_Alpha` ~0,
        // ZWrite 1 and Cutoff 0 *together* (a fragment the cutoff discards writes no depth). Printed on the
        // switch's own path so it answers for the shader the card actually asked for (2026-12-12).
        if let Some(d) = me_shader_xml_defaults(game_root, shader) {
            let say = |n: &str| d.0.iter().find(|(k, _)| k.eq_ignore_ascii_case(n)).map(|(_, v)| *v);
            // **Every declared value against the one in force.** The original's `SetShader` writes the
            // requested shader's XML defaults into the material; we only do that on the
            // `OK_ME_SWITCH_XML_DEFAULTS=1` arm (off by default), so each `differs=` below is a value the
            // original would have and we do not -- c07's `_Cutoff` is declared 0.1 while the prefab material
            // carries 0.5, a five-fold clip threshold. This line prints the DECLARED side, which is why it
            // reports the arm's cost while the arm is off (2026-12-12).
            let mut cmp: Vec<String> = Vec::new();
            for (k, v) in &d.0 {
                match material.float(k) {
                    Some(m) if (m - v).abs() > 1e-6 => cmp.push(format!("differs:{k}={v}/mat={m}")),
                    Some(_) => {}
                    None => cmp.push(format!("absent:{k}={v}")),
                }
            }
            for (k, v) in &d.1 {
                match material.colors.iter().find(|(c, _)| c.eq_ignore_ascii_case(k)).map(|(_, c)| *c) {
                    Some(m) if (0..4).any(|i| (m[i] - v[i]).abs() > 1e-6) => cmp.push(format!("differs_color:{k}")),
                    Some(_) => {}
                    None => cmp.push(format!("absent_color:{k}")),
                }
            }
            crate::profile::line(format!(
                "ok-extract: MESHADERDECL shader={shader} material={} declares_Alpha={:?} \
                 declares_AlphaOptionZWrite={:?} declares_AlphaOptionCutoff={:?} declares_CullOption={:?} \
                 declared={}+{} vs_material={:?}",
                key.3, say("_Alpha"), say("_AlphaOptionZWrite"), say("_AlphaOptionCutoff"),
                say("_CullOption"), d.0.len(), d.1.len(), cmp));
            // **`_Cutoff` alone takes the declared value, and that is OUR decision, not the original's rule.**
            // `MaterialAPI.SetShader` writes the requested shader's WHOLE XML default set into the material; we
            // write one named property. The census that bought this (2026-12-12, 12 cards / 39 switches) says why:
            // 35 of those 39 switches carry a declared value the material does not have, and in all but this one
            // the declared value is a **zero** standing against a live non-zero (`_rimpower` 0 vs 0.1 x21,
            // `_ShadowExtend` 0.5 vs 0.66 x21, `_rimV` 0 vs 0.4 x21, `_SpecularColor` x22) -- writing those would
            // zero shading the card actually asked for. `_Cutoff` is the exception because it is a **threshold**
            // rather than an intensity: 0.1 against the material's 0.5 is a five-fold clip threshold, and the
            // declared one is the one the shader's own passes were written around.
            // **The deliberate landing point**: the other 31 keep the material's live values, so we are NOT doing
            // what the original does -- the original would zero them too. Exposure of this line, measured: 1 card,
            // 1 material (c07's `cf_m_sirome_00` under `xukmi/MainAlphaPlus`, 4 switch records). The threshold /
            // intensity split is our judgement; extend it only with a census, not by analogy.
            // `OK_ME_SWITCH_CUTOFF=0` turns it off for attribution measurements.
            if std::env::var("OK_ME_SWITCH_CUTOFF").ok().as_deref() != Some("0") {
                if let Some((k, v)) = d.0.iter().find(|(k, _)| k.eq_ignore_ascii_case("_Cutoff")) {
                    let was = material.float("_Cutoff");
                    if was.map_or(true, |m| (m - v).abs() > 1e-6) {
                        crate::profile::late_write("me_switch_cutoff", "", &material.name, k, was, *v);
                        material.floats.retain(|n, _| !n.eq_ignore_ascii_case("_Cutoff"));
                        material.floats.insert(k.clone(), *v);
                        crate::profile::line(format!(
                            "ok-extract: MESWITCHCUTOFF material={} shader={shader} was={was:?} now={v}",
                            material.name));
                    }
                }
            }
        }
        let body_or_face = key.3.ends_with("_m_body") || key.3.starts_with("cf_m_face");
            if !body_or_face && std::env::var("OK_ME_SWITCH_XML_DEFAULTS").is_ok_and(|v| v == "1") {
                if let Some(defaults) = me_shader_xml_defaults(game_root, shader) {
                    // Keys whose value actually moves (a key already at the XML value is written but changes nothing).
                    let before = (material.floats.clone(), material.colors.clone());
                    let written = apply_me_shader_xml_defaults(&defaults, material);
                    let moved: Vec<String> = defaults.0.iter().filter(|(k, v)| before.0.iter().find(|(b, _)| b.eq_ignore_ascii_case(k)).map_or(true, |(_, b)| (b - *v).abs() > 1e-4)).map(|(k, v)| format!("{k}={v}")).chain(
                        defaults.1.iter().filter(|(k, v)| before.1.iter().find(|(b, _)| b.eq_ignore_ascii_case(k)).map_or(true, |(_, b)| b.iter().zip(v.iter()).any(|(x, y)| (x - y).abs() > 1e-4))).map(|(k, _)| k.clone())).collect();
                    crate::profile::line(format!("ok-extract: me switch xml defaults arm role={role} material={} shader={shader} written={written} moved={} [{}]", key.3, moved.len(), moved.join(" ")));
                }
            }
        }
        // **Every ME shader switch, with the rule that decided it.** `registered` alone cannot tell
        // "the list named this shader" from "no list resolved, so anything goes" -- and the second is
        // what assigns a name no recipe knows, which UE then draws with a generic material. `became=`
        // is read after the assignment, so a switch that was accepted but mapped to a Forge stand-in
        // is distinguishable from one that kept the requested name verbatim.
        // `rim=` is here because it is a **second** decision riding on the same call: `_rimV` is
        // only read in the `in-list` branch, so before the generation's list was read on a KK root
        // nothing reached it and every part had `rim=None`. It changes shading, so it needs its own
        // count and its own before/after, not a ride on this cut (2026-12-07).
        // **`why=` first, because that is the field a reader comes for and the one a cut line loses.**
        // The label itself is complete at the source (`&'static str`), but a log read through a grep window
        // or a column-limited viewer drops the tail, and `tree-no-usable-registration` and
        // `tree-no-usable-...` are not the same answer. Putting the decisive field in front of the
        // descriptive ones costs nothing and survives any truncation (B line, 2026-12-12).
        crate::profile::line(format!("ok-extract: me shader switch why={} role={role} material={} \
            want={shader} registered={registered} rim={has_rim:?} was={was} became={}",
            me_shader_last_reason(), key.3, material.shader));
        if let Some(queue) = queue { material.render_queue = *queue; }
    }
}

/// Material value naming a material the card reader draws with the installed xukmi/MainOpaquePlus program
/// (KKMainOpaquePlus.cpp) instead of its Shader Forge stand-in. Everything else (shader kind 2, the shared parents, the
/// packaged games) still treats the material as Forge main_opaque.
pub(crate) const MAIN_OPAQUE_PLUS_MARK: &str = "__OK_MainOpaquePlus";

/// Material Editor switched this material to xukmi/MainOpaquePlus and gave it its own reflection colour (`_ReflectCol`):
/// the colour comes from that shader's reflection term, which the Forge stand-in has not got. C041's bikini and thigh
/// strap are white and black textures tinted pink and brown that way (2026-11-29). Only then is the material marked;
/// a card that switches the shader without a reflection colour keeps drawing exactly as before.
pub(crate) fn mark_main_opaque_plus(
    overrides: Option<&crate::card::MeShaderMap>,
    colors: Option<&crate::card::MeColorMap>,
    outfit: i32,
    role: &str,
    property: Option<&str>,
    mesh: &mut ExtractedMesh,
) {
    let (Some(ot), Some(slot), Some(material)) = (me_object_type(role), me_slot(role, property), mesh.mat.as_mut()) else { return; };
    let coord = crate::material_editor::me_coordinate(ot, outfit);
    let name = crate::card::me_mat_key(&material.name);
    let switched = overrides.and_then(|map| map.get(&(ot, coord, slot, name.clone())))
        .is_some_and(|(shader, _)| shader.eq_ignore_ascii_case("xukmi/MainOpaquePlus"));
    // The stand-in is in place only when MaterialEditor could load the shader (apply_me_shader).
    if !switched || !material.shader.eq_ignore_ascii_case("Shader Forge/main_opaque") { return; }
    let reflect = colors.is_some_and(|map| map.keys().any(|(t, c, s, m, p)|
        *t == ot && *c == coord && *s == slot && *m == name && p.trim_start_matches('_').eq_ignore_ascii_case("ReflectCol")));
    if reflect { material.floats.insert(MAIN_OPAQUE_PLUS_MARK.into(), 1.0); }
}

/// How far xukmi's tessellation shaders (Material Editor `xukmi/*PlusTess`) push every vertex out along its normal,
/// the constant part only (a `_DisplaceTex` map's per-vertex term is not applied: C063/C064's fur hair): KKShadersPlus `KKPDisplace.cginc` offsets
/// `vertex.xyz += displace * v.normal * _DisplaceMultiplier * 0.01` (object space), where `displace` is the centred
/// `_DisplaceTex` sample (0 for the default gray in linear space) plus `_DisplaceFull`. Nothing else of the shader
/// (tessellation, Phong smoothing) is done here.
/// Why it matters: Alice's suit legs (`_DisplaceMultiplier` 0.02) and her socks (0.05) are nearly the same surface at
/// the toes; this constant 0.0003 decides which one is in front. Without it the suit showed through the socks; the
/// original showed the same pink once `_DisplaceFull` was set to 0 there (2026-12-02, Docs/ERROR_LOG.md).
pub(crate) fn me_tess_displacement(
    game_root: &Path,
    overrides: Option<&crate::card::MeShaderMap>,
    me_tex: Option<&crate::card::MeTexMap>,
    outfit: i32,
    role: &str,
    property: Option<&str>,
    mesh: &ExtractedMesh,
) -> Option<f32> {
    let (Some(ot), Some(slot), Some(material)) = (me_object_type(role), me_slot(role, property), mesh.mat.as_ref()) else { return None; };
    let coord = crate::material_editor::me_coordinate(ot, outfit);
    let name = crate::card::me_mat_key(&material.name);
    let (shader, _) = overrides?.get(&(ot, coord, slot, name.clone()))?;
    let amount = xukmi_tess_constant(shader, &material.floats)?;
    if !me_shader_game_switches(game_root, shader) { return None; }
    if me_tex.is_some_and(|map| map.keys().any(|(t, c, s, m, p)| *t == ot && *c == coord && *s == slot && *m == name && p.trim_start_matches('_').eq_ignore_ascii_case("DisplaceTex"))) {
        // A displacement map varies the offset per vertex; only the constant part is applied.
        eprintln!("ok-extract: xukmi tess displacement map on {} is not applied (constant part {amount} only)", mesh.name);
    }
    Some(amount)
}

/// Whether the game's MaterialEditor switches the material to `shader`, not whether we draw it: me_shader_registration
/// turns every xukmi shader but MainItemPlus down and keeps the prefab's Shader Forge one, whose vertices the game still
/// moves. A manifest registers the name and the game is not known to fail loading it (me_shader_registration_in_tree's
/// rule). An OK card answers it itself ("me-shader-loads", recorded when it is converted); one converted before that
/// was recorded takes yes: the shaders asked here are xukmi Vanilla+, a shared mod every base library carries, and
/// reading the tree for it is a gap (GAMEFS read_dir mods, alice.png would not open, 2026-12-02).
fn me_shader_game_switches(game_root: &Path, shader: &str) -> bool {
    let question = shader.to_ascii_lowercase();
    if let Some(found) = crate::tree_answers::lookup::<bool>("me-shader-loads", question.as_bytes()) { return found; }
    if crate::okstrict::active().is_some() && !crate::tree_answers::recording() { return true; }
    let found = crate::okstrict::scanning(|| {
        let wanted = format!("Name=\"{shader}\"");
        me_manifest_sections(game_root).iter().any(|(_, section)| section.contains(&wanted))
            && me_shader_game_loads(game_root, shader) != Some(false)
    });
    crate::tree_answers::record("me-shader-loads", question.as_bytes(), &found);
    found
}

/// The constant part of that offset for a shader name and the material's floats: `_DisplaceFull * _DisplaceMultiplier
/// * 0.01` (both default 0 in the shader), only for `xukmi/*PlusTess`; None when it is not one or the offset is 0.
pub(crate) fn xukmi_tess_constant<S: std::hash::BuildHasher>(shader: &str, floats: &std::collections::HashMap<String, f32, S>) -> Option<f32> {
    // OK_TESS_DISPLACE=0: without it, for a same-build comparison (the 2026-12-02 regression).
    if std::env::var("OK_TESS_DISPLACE").ok().as_deref() == Some("0") { return None; }
    let lower = shader.to_ascii_lowercase();
    if !lower.starts_with("xukmi/") || !lower.ends_with("plustess") { return None; }
    let float = |key: &str| floats.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| *v);
    let amount = float("_DisplaceFull").unwrap_or(0.) * float("_DisplaceMultiplier").unwrap_or(0.) * 0.01;
    (amount.is_finite() && amount != 0.).then_some(amount)
}

/// Every vertex moved `amount` along its (file-space) normal; before the first skin pass (`rest_positions` is copied
/// from `positions` then), so the skinned and rest geometry both carry it.
pub(crate) fn displace_along_normals(mesh: &mut ExtractedMesh, amount: f32) {
    if mesh.normals.len() != mesh.positions.len() { return; }
    let offset = |p: &mut [f32; 3], n: &[f32; 3]| {
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len > 1e-8 { for k in 0..3 { p[k] += n[k] / len * amount; } }
    };
    for (p, n) in mesh.positions.iter_mut().zip(&mesh.normals) { offset(p, n); }
    if mesh.rest_positions.len() == mesh.normals.len() {
        let normals = if mesh.rest_normals.len() == mesh.normals.len() { &mesh.rest_normals } else { &mesh.normals };
        for (p, n) in mesh.rest_positions.iter_mut().zip(normals) { offset(p, n); }
    }
}

pub(crate) fn apply_me_floats(
    overrides: &crate::card::MeFloatMap,
    outfit: i32,
    role: &str,
    property: Option<&str>,
    mesh: &mut ExtractedMesh,
) {
    let (Some(ot), Some(slot), Some(mat)) = (me_object_type(role), me_slot(role, property), mesh.mat.as_mut()) else { return; };
    let name = crate::card::me_mat_key(&mat.name);
    for ((t, coord, s, material, prop), value) in overrides {
        if *t == ot && *coord == crate::material_editor::me_coordinate(ot, outfit) && *s == slot && *material == name {
            let key = if prop.starts_with('_') { prop.clone() } else { format!("_{prop}") };
            // Card properties are parsed lowercase, but Unity material keys
            // retain their original case. Replace the old key so an exact
            // material lookup cannot shadow the saved MaterialEditor value.
            let authored_key = mat.floats.keys()
                .find(|existing| existing.eq_ignore_ascii_case(&key))
                .cloned().unwrap_or_else(|| key.clone());
            let was = mat.floats.iter().find(|(k, _)| k.eq_ignore_ascii_case(&key)).map(|(_, v)| *v);
            mat.floats.retain(|existing, _| !existing.eq_ignore_ascii_case(&key));
            mat.floats.insert(authored_key, *value);
            // **Which writer the delivered value came from.** The `stage=as_delivered` line in
            // `session::from_mesh` says what crosses the ABI but not who wrote it last, and of the
            // four writers of `_DetailNormalMapScale` this is the only one that can write anything
            // other than the card's own `detailPower`. Without this line, "the card's ME overrode
            // it" and "we computed detailPower wrong" give the same reading.
            //
            // 2026-12-11: generalised to `LATE_WRITE_KEYS`, because the same blind spot bit a second key.
            // This loop has **no whitelist** -- it writes whatever the card's ME names -- so it can replace
            // `_linetexon` after `extract.rs` already self-reported the value we computed, and that is a
            // candidate for c09 reading 1 in our log and 0 on the live material.
            crate::profile::late_write("me_override", role, &name, &key, was, *value);
        }
    }
}

/// The XML defaults MaterialAPI.SetShader writes after the switch (`me_shader_xml_defaults`), on the body's and the
/// face's material when the switch to `target` took (the material's shader is now `target`): after the card's draw
/// settings, before its ME floats and colours, the game's order. Body (12 KK cards, ledger 一之二百六十四之十: every
/// KKUTS body's values match the reference after it). What it changes on screen there is one key: `_2nd_ShadeColor` 0.6 (our
/// recipe default) -> 0.75; a single-key arm moved the body exactly as far as all the defaults did, so the other body
/// keys are a measured no-op on those cards. The face's switch runs the same SetShader in the game and takes the same
/// defaults (ledger 264-20). Its values match the reference after it, yet the picture moves AWAY from the reference on
/// 6/6 cards (`_1st_ShadeColor` 0.75 -> 0.85 lightens the face's shade). That held after the light (key light,
/// cast shadow, ambient), the display LUT and both candidate `_ambientshadowG` rgb values were matched or removed
/// (ledgers 264-16, -18, -20); no credible component was left. So this follows the source, and the direction of the
/// remaining difference is unknown: distance to the reference is not this cut's closing condition.
pub(crate) fn apply_me_body_xml_defaults(game_root: &Path, target: &str, body: bool, mesh: &mut ExtractedMesh) {
    let Some(mat) = mesh.mat.as_mut() else { return; };
    if !mat.shader.eq_ignore_ascii_case(target) { return; }
    let role = if body { "body" } else { "head" };
    let Some(defaults) = me_shader_xml_defaults(game_root, target) else {
        eprintln!("ok-extract: me xml defaults none role={role} material={} shader={target}", mat.name);
        return;
    };
    let written = apply_me_shader_xml_defaults(&defaults, mat);
    eprintln!("ok-extract: me xml defaults role={role} material={} shader={target} floats={} colors={} written={written} not_modelled={}",
        mat.name, defaults.0.len(), defaults.1.len(), defaults.2);
}

/// ChaControl writes CustomTextureControl.matDraw settings after texture
/// creation, before MaterialEditor reload. Prefab values are not card gloss.
pub(crate) fn apply_native_skin_draw_settings(
    game_root: &Path,
    mesh: &mut ExtractedMesh,
    card: &CardInfo,
    outfit: i32,
    body: bool,
) {
    let role = if body { "body" } else { "head" };
    if let Some(mat) = mesh.mat.as_mut() {
        let set_f = |mat: &mut crate::unity::MeshMaterial, key: &str, value: f32| {
            mat.floats.retain(|k, _| !k.eq_ignore_ascii_case(key));
            mat.floats.insert(key.into(), value);
        };
        let set_c = |mat: &mut crate::unity::MeshMaterial, key: &str, value: [f32; 4]| {
            mat.colors.retain(|k, _| !k.eq_ignore_ascii_case(key));
            mat.colors.insert(key.into(), value);
        };
        if body {
            set_f(mat, "_DetailNormalMapScale", card.body_detail_power);
            set_f(
                mat,
                "_SpecularPower",
                card.skin_gloss_power + (1. - card.skin_gloss_power) * card.skin_tuya_rate.clamp(0., 1.),
            );
            set_f(mat, "_SpecularPowerNail", card.nail_gloss_power);
            set_f(mat, "_nipsize", card.areola_size);
            set_f(mat, "_nip_specular", card.nip_gloss_power);
            set_f(mat, "_linetexon", if card.body_draw_add_line { 1. } else { 0. });
            set_c(mat, "_overcolor1", card.nip_color);
            set_c(mat, "_overcolor2", card.underhair_color);
        } else {
            set_f(mat, "_DetailNormalMapScale", card.face_detail_power);
            set_f(mat, "_SpecularPower", card.cheek_gloss_power);
            set_f(mat, "_SpecularPowerNail", card.lip_gloss_power);
        }
    }
    // **Who may switch the shared skin renderer's shader: the names a recipe of ours draws.**
    //
    // This held its own list of 8 names, written to keep unintegrated `xukmi/SkinPlus` out -- **a black
    // list's intent written as a white list**, so every name nobody thought of went out with it,
    // `kkutsitem` among them, which we do have a program for (`KKUTSItemBindings.inl`), and the reference
    // KK draws c06's body as `KKUTSitem` while we drew Forge. That list was a strict subset of the two
    // helpers next door, so it is gone: the families come from `is_kkuts_shader` (`lib.rs:291`, which
    // already has `kkutsitem`, `kkutsitem_tess`, `kkutshair`, `kkutseye`, `kkutseyew`) and
    // `is_kkuss_shader` (`:320`, `kkussitem`, `kkusshair`) -- the same answer the rest of the tree uses
    // for "do we have this program" -- and the two `main_skin` names are the native skin recipe this
    // function *is*. See `me_shader_skin_recipe_is_ours`.
    //
    // **Why a test here at all, rather than letting `apply_me_shader` decide:** handing it every entry
    // was measured and it breaks an existing card. `me_shader_registration`'s last exit reads the tree
    // (`me_shader_registration_in_tree`) through `okstrict::scanning`, so for a name that is in no
    // generation list and in neither family the ask becomes a **recorded question**; an OK card converted
    // before anything asked it has no answer, and a strict open then fails on the gap. Over the 101 OK
    // cards that took **C035** from `ok` to `FAIL` -- `okLt me-shader xukmi/skinplus`, 3 failed -> 4
    // failed (verify135, 2026-12-08) -- for a name we refuse either way. A new query has to be optional
    // on assets that already exist; refusing before the ask is how this one stays optional, and it is
    // also the cheaper answer (no query at all for a name no recipe covers).
    //
    // Measured on the 101 OK cards (`me shader ask role=body`, the instrument added for exactly this
    // question): 4242 asks = 4110 with no entry + **132 refused** (90 `xukmi/SkinPlus` + 42 an empty
    // name), and **`supported=true` 0** -- no card in that population asks for a name we can draw, so
    // this cut is a no-op there and its subject is the other population (KK source cards, `KKUTSitem`).
    let asked = mesh
        .mat
        .as_ref()
        .and_then(|mat| card.me_shader.get(&(4, 0, 0, crate::card::me_mat_key(&mat.name))).cloned());
    if asked.is_none() {
        // "This site ran and the card named no shader for this material" has to be its own reading:
        // without it, the absence of a switch line still conflates that with "this site never ran",
        // which is the shape of the unanswerable 0 this instrument replaced.
        crate::profile::line(format!("ok-extract: me shader ask role={role} material={} want=- supported=-",
            mesh.mat.as_ref().map_or("-", |m| m.name.as_str())));
    }
    let switched_to_forge_skin = asked
        .is_some_and(|(target, queue)| {
            let supported = me_shader_skin_recipe_is_ours(&target);
            // Printed before the branch, so a `supported=false` line exists whether or not the queue is
            // copied -- the refusal is the reading, not its side effect.
            crate::profile::line(format!("ok-extract: me shader ask role={role} material={} want={target} \
                supported={supported}", mesh.mat.as_ref().map_or("-", |m| m.name.as_str())));
            if supported {
                let prev = mesh.mat.as_ref().map(|m| m.shader.clone()).unwrap_or_default();
                apply_me_shader(game_root, Some(&card.me_shader), 0, role, None, mesh);
                apply_me_body_xml_defaults(game_root, &target, body, mesh);
                mesh.mat.as_ref().is_some_and(|m| {
                    m.shader.eq_ignore_ascii_case("Shader Forge/main_skin")
                        && !prev.eq_ignore_ascii_case("Shader Forge/main_skin")
                })
            } else {
                if let (Some(q), Some(mat)) = (queue, mesh.mat.as_mut()) {
                    mat.render_queue = q;
                }
                false
            }
        });
    if switched_to_forge_skin {
        if let Some(mat) = mesh.mat.as_mut() {
            // Unity's Material.shader setter preserves existing serialized values and
            // populates ShaderLab defaults only for properties absent on the material.
            for (key, default_val) in [
                ("_SpeclarHeight", 0.98f32),
                ("_ShadowExtend", 1.0),
                ("_rimpower", 0.5),
                ("_rimV", 0.0),
                ("_nipsize", 0.5),
                ("_nip_specular", 0.5),
                ("_alpha_a", 1.0),
                ("_alpha_b", 1.0),
                ("_linetexon", 1.0),
                ("_notusetexspecular", 0.0),
            ] {
                if !mat.floats.keys().any(|k| k.eq_ignore_ascii_case(key)) {
                    mat.floats.insert(key.into(), default_val);
                }
            }
            for (key, default_col) in [
                ("_ShadowColor", [0.628f32, 0.628, 0.628, 1.0]),
                ("_SpecularColor", [1.0, 1.0, 1.0, 0.0]),
            ] {
                if !mat.colors.keys().any(|k| k.eq_ignore_ascii_case(key)) {
                    mat.colors.insert(key.into(), default_col);
                }
            }
        }
    }
    apply_me_floats(&card.me_float, outfit, role, None, mesh);
    if mesh.mat.as_ref().is_some_and(|m| crate::is_kkuts_shader(&m.shader) || crate::is_kkuss_shader(&m.shader)) {
        let convert_normals = material_editor_converts_normals(game_root);
        for &slot in crate::KKUTS_EXTRA_TEXTURE_SLOTS.iter().chain(["_overtex1", "_overtex2", "_overtex3", "_expression"].iter()) {
            let prop = slot.trim_start_matches('_').to_ascii_lowercase();
            let override_png = me_texture(Some(&card.me_tex), outfit, role, None, mesh, &prop).map(|p| p.to_vec());
            let is_override = override_png.is_some();
            if let Some(data) = override_png.or_else(|| mesh.shader_extra_textures.remove(slot)) {
                if is_override { mark_material_editor_texture(mesh, slot); }
                let data = if matches!(slot, "_NormalMapForMatCap" | "_NormalMapa") && convert_normals {
                    let srgb = is_override || mesh.runtime_textures.get(&format!("_OKSource{}", slot.trim_start_matches('_'))).is_some_and(|s| s[3] == 1);
                    mark_native_runtime_normal_texture(mesh, slot);
                    let data = normal_map_stored_png_from(data, srgb, !is_override, is_override, slot);
                    // **This one was invisible, and its silence was read as a ruled-out cause.** The body's matcap
                    // normal takes the *same* MaterialEditor payload as `_NormalMap` on the five mottled cards
                    // (crc f7252ce2), but here `srgb` is true for an override, so unlike `_NormalMap` it **does** go
                    // through `OK_NORMAL_RAW`. The per-part line only existed at `push.rs`, so this layer never
                    // appeared in it and "the switch reaches nothing" came out of an incomplete instrument
                    // (AGENTS.md: 「量不出來」不等於「排除」).
                    crate::clothes_texture::note_normal_map(role, &format!("{}{slot}", mesh.name), &data, srgb);
                    data
                } else if is_override { data } else { flip_png_v(&data).unwrap_or(data) };
                mesh.shader_extra_textures.insert(slot.into(), data);
            }
        }
    }
    if let Some(mat) = mesh.mat.as_mut() {
        let name = crate::card::me_mat_key(&mat.name);
        for ((t, coord, s, material, prop), value) in &card.me_color {
            if *t == 4 && *coord == 0 && *s == 0 && *material == name {
                let requested = if prop.starts_with('_') { prop.clone() } else { format!("_{prop}") };
                let key = mat
                    .colors
                    .keys()
                    .find(|existing| existing.eq_ignore_ascii_case(&requested))
                    .cloned()
                    .unwrap_or_else(|| requested.clone());
                // Who wrote the shade/tone colours. The shoot reads `_1st/_2nd_ShadeColor` and `_BaseColor` off
                // the live material and cannot tell "the card authored this" from "we computed it"; this line
                // can, and `was=` separates "the card set 0.955" from "the card dimmed our 1.0 to 0.955".
                let was = mat.colors.iter().find(|(k, _)| k.eq_ignore_ascii_case(&requested)).map(|(_, v)| *v);
                crate::profile::late_write_color("me_color", "", &mat.name, &requested, was, *value);
                mat.colors.retain(|existing, _| !existing.eq_ignore_ascii_case(&requested));
                mat.colors.insert(key, *value);
            }
        }
    }
}

/// `MaterialAPI.CopyMaterial` appends a second material to the renderer. Unity
/// draws its last material over the same submesh when there are more materials
/// than mesh submeshes. Replay this before per-material ME overrides.
pub(crate) fn apply_me_material_copies(
    meshes: &mut Vec<ExtractedMesh>,
    copies: &[crate::card::MeMaterialCopy],
    outfit: i32,
    role: &str,
    property: Option<&str>,
) {
    let additions = me_material_copy_layers(meshes,copies,outfit,role,property);
    meshes.extend(additions);
}

pub(crate) fn me_material_copy_layers(
    meshes: &[ExtractedMesh], copies: &[crate::card::MeMaterialCopy], outfit: i32, role: &str, property: Option<&str>,
) -> Vec<ExtractedMesh> {
    let (Some(ot), Some(slot)) = (me_object_type(role), me_slot(role, property)) else { return Vec::new(); };
    let mut additions = Vec::new();
    let mut copied=std::collections::HashSet::new();
    for copy in copies.iter().filter(|c| c.object_type == ot && c.slot == slot
        && (!matches!(ot,1|2) || c.coordinate == outfit)) {
        if !copied.insert((&copy.source,&copy.copy)){continue;}
        let same_renderer = |a: &ExtractedMesh, b: &ExtractedMesh| {
            a.path_id == b.path_id && a.name == b.name && a.renderer_ids == b.renderer_ids
                && a.renderer_names == b.renderer_names
        };
        let mut append = Vec::new();
        // The original copies the last matching material once per renderer, even when
        // the same material is assigned to multiple slots.
        for mesh in meshes.iter().chain(additions.iter()).rev() {
            let Some(mat) = mesh.mat.as_ref() else { continue; };
            let matches = crate::card::me_mat_key(&mat.name)==copy.source ||
                (role=="head" && !mat.name.to_ascii_lowercase().contains(".mecopy")
                    && crate::material_editor::me_face_mat_names(&mesh.name).iter().any(|alias|alias==&copy.source)
                    && !meshes.iter().chain(&additions).any(|part|same_renderer(mesh,part)
                        && part.mat.as_ref().is_some_and(|mat|crate::card::me_mat_key(&mat.name)==copy.source)));
            if !matches
                || append.iter().any(|part| same_renderer(mesh, part)) { continue; }
            let mut extra = mesh.clone();
            extra.mat.as_mut().unwrap().name = copy.copy.clone();
            // Each expanded row of the same renderer retains the same vertex buffers.
            // The appended material draws on the last submesh when all the slots are occupied.
            let last = meshes.iter().filter(|part| same_renderer(mesh, part)).max_by_key(|part| part.submesh_index);
            if let Some(last) = last.filter(|part| part.submesh_index + 1 == part.submesh_ranges.len()) {
                extra.submesh_index = last.submesh_index;
                extra.indices.clone_from(&last.indices);
            }
            append.push(extra);
        }
        additions.extend(append.into_iter().rev());
    }
    additions
}

#[cfg(test)]
#[test]
fn material_copy_appends_to_each_renderers_last_submesh() {
    let part = |renderer: i64, submesh: usize, name: &str, color: u8| {
        ExtractedMesh {
            name: "mesh".into(),
            path_id: 12,
            renderer_ids: vec![renderer],
            renderer_names: vec![format!("renderer{renderer}")],
            mat: Some(crate::unity::MeshMaterial { name: name.into(), ..Default::default() }),
            texture_png: Some(vec![color]),
            submesh_ranges: vec![(0,3,0), (3,3,0), (6,3,0)],
            submesh_index: submesh,
            indices: vec![3 * submesh as u32, 3 * submesh as u32 + 1, 3 * submesh as u32 + 2],
            ..Default::default()
        }
    };
    let mut meshes = (1..=2).flat_map(|renderer| [
        part(renderer, 0, "base", 10),
        part(renderer, 1, "base", 20),
        part(renderer, 2, "other", 30),
    ]).collect::<Vec<_>>();
    let copies = [("base", "base.MECopy1"), ("base.MECopy1", "base.MECopy1.MECopy1")].map(|(source, copy)| {
        crate::card::MeMaterialCopy {
            object_type: 2, coordinate: 0, slot: 0,
            source: crate::card::me_mat_key(source), copy: copy.into(),
        }
    });
    apply_me_material_copies(&mut meshes, &copies, 0, "accessory", Some("accessory0"));
    assert_eq!(meshes.len(), 10);
    for (row, (copy, renderer)) in meshes[6..].iter().zip(copies.iter().flat_map(|copy| [(copy, 1), (copy, 2)])) {
        assert_eq!(row.mat.as_ref().unwrap().name, copy.copy);
        assert_eq!(row.renderer_ids, vec![renderer]);
        assert_eq!(row.indices, vec![6, 7, 8]);
        assert_eq!(row.submesh_index, 2);
        assert_eq!(row.texture_png.as_deref(), Some(&[20][..]));
    }
}

pub(crate) fn apply_me_material_layout(
    meshes: &mut Vec<ExtractedMesh>, card: &CardInfo, outfit: i32, role: &str, property: Option<&str>,
) {
    apply_me_material_copies(meshes, &card.me_copies, outfit, role, property);
    let (Some(object), Some(slot)) = (me_object_type(role),me_slot(role,property)) else { return; };
    let coordinate = crate::material_editor::me_coordinate(object,outfit);
    if !card.me_names.is_empty() {
        let mut split = Vec::new();
        for mesh in meshes.iter_mut() {
            if mesh.renderer_names.len() < 2 { continue; }
            let Some(material) = mesh.mat.as_ref() else { continue; };
            let name = crate::card::me_mat_key(&material.name);
            let mut index = 0;
            while index < mesh.renderer_names.len() && mesh.renderer_names.len() > 1 {
                let renderer = &mesh.renderer_names[index];
                if !card.me_names.iter().any(|r| (r.object_type,r.coordinate,r.slot)==(object,coordinate,slot)
                    && r.source==name && r.renderer.eq_ignore_ascii_case(renderer)) {
                    index += 1;
                    continue;
                }
                let mut part = mesh.clone();
                part.renderer_names = vec![mesh.renderer_names.remove(index)];
                if mesh.renderer_ids.len() == mesh.renderer_names.len()+1 {
                    part.renderer_ids = vec![mesh.renderer_ids.remove(index)];
                }
                split.push(part);
            }
        }
        meshes.extend(split);
    }
    for mesh in meshes {
        apply_me_material_identity(mesh, card, outfit, role, property);
    }
}

pub(crate) fn apply_me_material_identity(
    mesh: &mut ExtractedMesh, card: &CardInfo, outfit: i32, role: &str, property: Option<&str>,
) {
    if card.me_names.is_empty() && card.me_keywords.is_empty() { return; }
    let (Some(object), Some(slot), Some(mat)) = (me_object_type(role),me_slot(role,property),mesh.mat.as_mut()) else { return; };
    let coordinate = crate::material_editor::me_coordinate(object,outfit);
    let key = crate::card::me_mat_key(&mat.name);
    let aliases = if role=="head" && !card.me_copies.iter().any(|copy|copy.object_type==object&&crate::card::me_mat_key(&copy.copy)==key) {
        crate::material_editor::me_face_mat_names(&mesh.name)
    } else {Vec::new()};
    let matches = |name:&str| name==key || aliases.iter().any(|alias|crate::card::me_mat_key(alias)==name);
    if let Some(rename) = card.me_names.iter().find(|r| (r.object_type,r.coordinate,r.slot)==(object,coordinate,slot)
        && matches(&r.source) && (mesh.renderer_names.iter().all(|name|name.eq_ignore_ascii_case(&r.renderer)))
        && (!mesh.renderer_names.is_empty() || mesh.name.eq_ignore_ascii_case(&r.renderer))) {
        mat.name.clone_from(&rename.name);
    }
    let active = crate::card::me_mat_key(&mat.name);
    let rows = card.me_keywords.get(&(object,coordinate,slot,active.clone())).or_else(|| {
        (active==key).then(||aliases.iter().find_map(|name|card.me_keywords.get(&(object,coordinate,slot,crate::card::me_mat_key(name))))).flatten()
    });
    if let Some(rows) = rows {
        for (keyword,enabled) in rows {
            mat.keywords.retain(|value|!value.eq_ignore_ascii_case(keyword));
            if *enabled { mat.keywords.push(keyword.clone()); }
        }
    }
}

/// Accessory colour, in game order:
/// 1. `ChangeAccessoryColor` per renderer group
/// 2. `HairAccessoryCustomizer.UpdateAccessory` when the slot has `HairAccessoryInfo`
/// 3. Material Editor colour properties
/// Albedo is baked with the material shader's ColorMask formula. Material
/// Editor MainTex replaces the source before that bake.
/// `rendAlpha` with `color[3].a == 0` is dropped.
pub(crate) fn color_accessory_meshes(
    game_root: &Path,
    zip: Option<&Path>,
    entry: &ListEntry,
    card: &CardInfo,
    property: &str,
    outfit: i32,
    meshes: &mut Vec<ExtractedMesh>,
    head_texs: &[(String, Vec<u8>)],
    body_texs: &[(String, Vec<u8>)],
    selected_hair_gloss: Option<&[u8]>,
) {
    apply_me_material_layout(meshes, card, outfit, "accessory", Some(property));
    let slot = accessory_slot_from_property(property);
    let part = slot.and_then(|s| card.accessory.get(s));
    let card_cols = part
        .map(|a| [a.color, a.color2, a.color3, a.color4])
        .unwrap_or([[1.0; 4]; 4]);
    let mut use_hint = crate::appearance::timings::measure("color.use_hint",||accessory_bundle_shared(game_root, zip, entry)
        .and_then(|b| crate::unity::parse_bundle_ref(&b.0).accessory_color_use(&entry.main_data)));
    // ClothesToAccessories.ConvertToChaAccessoryComponent converts a hair
    // prefab without an accessory component: rendNormal=rendHair,
    // rendAlpha=rendAccessory, useColor01/02/03=true. A genuine accessory's
    // authored renderer map is retained.
    if (101..=104).contains(&entry.category_no) {
        if let Some(hint)=use_hint.as_mut().filter(|h|h.has_hair_component && !h.has_accessory_component) {
            hint.normal=hint.custom_hair.clone();hint.alpha=hint.rend_accessory.clone();
            hint.hair.clear();hint.use01=true;hint.use02=true;hint.use03=true;
        }
    }
    let hac = slot.and_then(|s| card.hair_acc.get(&(outfit, s as i32)).copied());
    if let (Some(hint), Some(info)) = (use_hint.as_ref(), hac) {
        if hint.has_hair_component {
            apply_hair_accessory_length(meshes, hint, info.hair_length);
        }
    }
    let hair0 = &card.hair_parts[0];
    let entry_mask = {
        let n = entry.info("ColorMaskTex");
        if !n.is_empty() && n != "0" {
            Some(n)
        } else {
            None
        }
    };
    let mask_cache: std::sync::Mutex<std::collections::HashMap<String, Option<Vec<u8>>>> = Default::default();
    let color_key = ["_Color", "_Color2", "_Color3"];
    // Each renderer is coloured on its own (texture bakes, alpha, glass: decoded and encoded per texture): renderers
    // are coloured in parallel in the open's pool (its pack), kept in their order.
    let colour = |mut m: ExtractedMesh| -> Option<ExtractedMesh> {
        apply_me_shader(game_root, Some(&card.me_shader), outfit, "accessory", Some(property), &mut m);
        apply_me_floats(&card.me_float, outfit, "accessory", Some(property), &mut m);
        let shader = m
            .mat
            .as_ref()
            .map(|mm| mm.shader.to_ascii_lowercase())
            .unwrap_or_default();
        let in_normal = use_hint
            .as_ref()
            .map(|u| ids_hit(&m.renderer_ids, &u.normal))
            .unwrap_or(false);
        let in_alpha = use_hint
            .as_ref()
            .map(|u| ids_hit(&m.renderer_ids, &u.alpha))
            .unwrap_or(false);
        let in_hair = use_hint
            .as_ref()
            .map(|u| ids_hit(&m.renderer_ids, &u.hair))
            .unwrap_or(false);
        let in_custom_hair = use_hint
            .as_ref()
            .map(|u| u.has_hair_component && ids_hit(&m.renderer_ids, &u.custom_hair))
            .unwrap_or(false);
        let in_rend_acc = use_hint
            .as_ref()
            .map(|u| u.has_hair_component && ids_hit(&m.renderer_ids, &u.rend_accessory))
            .unwrap_or(false);
        m.hair_shader_hint = shader.is_empty() && (in_hair || in_custom_hair);
        if in_custom_hair && hac.is_some() {
            // HairAccessoryCustomizer.UpdateAccessory writes ChaControl's
            // selected texHairGloss, then clears it when HairGloss is false.
            m.hair_gloss_png = selected_hair_gloss.map(|png| png.to_vec());
        }
        let known = use_hint
            .as_ref()
            .map(|u| !u.normal.is_empty() || !u.alpha.is_empty() || !u.hair.is_empty())
            .unwrap_or(false);
        // 0 = authored default, 1 = rendNormal, 2 = rendAlpha, 3 = rendHair.
        let role: u8 = if in_hair {
            3
        } else if in_alpha {
            2
        } else if in_normal {
            1
        } else if !known {
            1
        } else {
            0
        };
        if std::env::var("OK_ACCCOLOR").is_ok() {
            eprintln!("ok-extract: ACCROLE {} cat={} role={role} known={known} card_cols={card_cols:?} ids={:?} hint(normal={} alpha={} hair={} custom={} rendacc={} hairC={} accC={})",
                m.name, entry.category_no, m.renderer_ids,
                use_hint.as_ref().map(|u|u.normal.len()).unwrap_or(0),
                use_hint.as_ref().map(|u|u.alpha.len()).unwrap_or(0),
                use_hint.as_ref().map(|u|u.hair.len()).unwrap_or(0),
                use_hint.as_ref().map(|u|u.custom_hair.len()).unwrap_or(0),
                use_hint.as_ref().map(|u|u.rend_accessory.len()).unwrap_or(0),
                use_hint.as_ref().map(|u|u.has_hair_component).unwrap_or(false),
                use_hint.as_ref().map(|u|u.has_accessory_component).unwrap_or(false));
        }
        let mut cols = [
            mat_color(&m, color_key[0]),
            mat_color(&m, color_key[1]),
            mat_color(&m, color_key[2]),
            mat_color(&m, "_Color4"),
        ];
        // 1. ChangeAccessoryColor.
        match role {
            1 => {
                let use_i = |i: usize| match use_hint.as_ref() {
                    Some(u) => [u.use01, u.use02, u.use03][i],
                    None => true,
                };
                if use_i(0) {
                    cols[0] = card_cols[0];
                }
                if use_i(1) {
                    cols[1] = card_cols[1];
                }
                if use_i(2) {
                    cols[2] = card_cols[2];
                }
            }
            2 => {
                cols[3] = card_cols[3];
            }
            3 => {
                let s = hair0.start_color;
                cols[0] = s;
                cols[1] = s;
                cols[2] = s;
            }
            _ => {}
        }
        // Which of these are her hair's (live_hair.rs): `_Color`.. `_Color3`, the outline, the gloss.
        let mut hairs: [Option<usize>; 5] = if role == 3 { [Some(1), Some(1), Some(1), None, None] } else { [None; 5] };
        // 2. HairAccessoryCustomizer.UpdateAccessory (postfix, so it wins).
        if let Some(info) = hac {
            if in_custom_hair {
                if info.color_match {
                    cols[0] = hair0.color;
                    cols[1] = hair0.start_color;
                    cols[2] = hair0.end_color;
                    hairs = [Some(0), Some(1), Some(2), Some(3), Some(4)];
                }
                // HairAccessoryCustomizer.UpdateAccessory writes the hair
                // outline colour after ChangeAccessoryColor. The authored
                // bundle value can be a placeholder (red on some mod hairs).
                let outline = if info.color_match { hair0.outline_color } else { info.outline_color };
                set_material_color(&mut m, "_LineColor", outline);
                set_material_color(&mut m,"_GlossColor",if info.color_match {hair0.gloss_color} else {info.gloss_color});
                if !info.hair_gloss {
                    m.hair_gloss_png = None;
                }
            }
            if in_rend_acc {
                cols[0] = info.accessory_color;
                cols[1] = info.accessory_color;
                cols[2] = info.accessory_color;
                hairs[..3].fill(None);
            }
        }
        // **Where a hair accessory's colour actually comes from** (2026-12-17): the card writes one colour, the
        // plugin can replace it with the hair's, and the picture is the last writer's. The reading before this was
        // taken off the screen with a mean over a whole region, which averages a highlight into a shadow and says
        // "same colour family" about a wine red next to a pink.
        if std::env::var("OK_ACCCOLOR").is_ok() {
            eprintln!(
                "ok-extract: ACCCOLS {} cat={} role={role} in_custom_hair={in_custom_hair} in_rend_acc={in_rend_acc} \
                 hac={:?} hair0(color={:?} start={:?} end={:?}) card={card_cols:?} final={cols:?}",
                m.name,
                entry.category_no,
                hac.map(|h| (h.color_match, h.hair_gloss, h.accessory_color, h.outline_color, h.gloss_color)),
                hair0.color,
                hair0.start_color,
                hair0.end_color,
            );
        }
        // 3. Material Editor colours override the shader colours.
        for (i, key) in color_key.iter().enumerate() {
            if let Some(c) = me_shader_color(card, outfit, property, &m, key) {
                cols[i] = c;
                hairs[i] = None;
            }
        }
        crate::live_hair::mark(&mut m, 0, hairs);
        if let Some(c) = me_shader_color(card, outfit, property, &m, "_LineColor") {
            set_material_color(&mut m, "_LineColor", c);
        }
        if let Some(c)=me_shader_color(card,outfit,property,&m,"_GlossColor"){set_material_color(&mut m,"_GlossColor",c);}
        if let Some(c) = me_shader_color(card, outfit, property, &m, "_Color4") {
            cols[3] = c;
        }
        // rendAlpha && color[3].a == 0: the game disables that renderer.
        if role == 2 && cols[3][3] == 0.0 {
            eprintln!("ok-extract: skip rendAlpha a=0 {}", m.name);
            return None;
        }
        let mask_name = m
            .mat
            .as_ref()
            .and_then(|mm| mm.slot("_ColorMask"))
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| entry_mask.clone());
        let me_mask_png = me_texture(Some(&card.me_tex), outfit, "acc", Some(property), &m, "colormask")
            .map(|png| png.to_vec());
        let mask_from_me = me_mask_png.is_some();
        let mask_png = me_mask_png.or_else(|| m.color_mask_png.clone()).or_else(|| {
            mask_name.as_ref().and_then(|n| {
                let cached = mask_cache.lock().unwrap_or_else(|e| e.into_inner()).get(n).cloned();
                cached.unwrap_or_else(|| {
                    let png = png_from_list_entry(game_root, entry, &[n.as_str()], head_texs, body_texs);
                    mask_cache.lock().unwrap_or_else(|e| e.into_inner()).insert(n.clone(), png.clone());
                    png
                })
            })
        });
        // ME SetTexture replaces the albedo, then the shader still multiplies
        // ColorMask colours. A card TextureDictionary PNG is that source, not a
        // captured RenderTexture, so bake after the swap. White hair colours
        // (March 7th) leave an already-pink ME texture unchanged.
        let me_main_png = me_maintex(Some(&card.me_tex), outfit, "acc", Some(property), &m)
            .map(|png| png.to_vec());
        let main_from_me = me_main_png.is_some();
        if let Some(me) = me_main_png {
            m.texture_png = Some(me);
            mark_material_editor_main_texture(&mut m);
        }
        // Studio items (main_item_studio, _alpha) draw through the same ColorMask mix (SessionPart item_draw). A
        // Material Editor shader swap onto a hair accessory keeps the hair material's own colours; the colours the
        // game writes (ChangeAccessoryColor, HairAccessoryCustomizer) must reach the material, not a baked albedo.
        let studio_item = shader.contains("main_item_studio") && !shader.contains("_add");
        if studio_item || crate::is_kkuts_surface_shader(&shader) || crate::is_kkuss_item_shader(&shader) || matches!(shader.as_str(),"xukmi/mainitemplus"|"shader forge/main_item"|"shader forge/main_alpha"|"shader forge/main_opaque") {
            // Keep shader inputs separate. Its fragment performs linear
            // ColorMask mixing; baking gamma colours here double-applies them.
            for (key,color) in color_key.iter().zip(cols.iter()) {set_material_color(&mut m,key,*color);}
            if mask_from_me {mark_material_editor_texture(&mut m,"_ColorMask");}
            m.color_mask_png=mask_png;
            if studio_item {
                // A serialized null _MainTex samples the shader's white default, not a bundle fallback texture.
                let null_main=m.mat.as_ref().is_some_and(|mat| mat.slot("_MainTex").is_none_or(str::is_empty));
                if m.texture_png.is_none() || (null_main && !main_from_me) {m.texture_png=crate::unity::solid_png([1.0;4],8,8);}
                scale_studio_item_alpha(&mut m,&shader);
            } else if crate::is_kkuts_surface_shader(&shader) || crate::is_kkuss_item_shader(&shader) {
                let null_main=m.mat.as_ref().is_some_and(|mat| mat.slot("_MainTex").is_none_or(str::is_empty));
                if m.texture_png.is_none() || (null_main && !main_from_me) {m.texture_png=crate::unity::solid_png([1.0;4],8,8);}
            }
            return Some(m);
        }
        if is_native_hair_shader(&shader) || crate::is_kkuts_hair_shader(&shader) || crate::is_kkuss_hair_shader(&shader) || m.hair_shader_hint {
            // Shader Forge/main_hair samples the full-resolution ColorMask in
            // its pixel program. Baking it into a null MainTex's 8x8 white
            // fallback destroys the mask's strand detail and its mip chain.
            for (key, color) in color_key.iter().zip(cols.iter()) {
                set_material_color(&mut m, key, *color);
            }
            if mask_from_me {
                // MaterialEditor replaces this Texture2D with a runtime RT.
                // Its authored sampler metadata no longer describes the input.
                m.runtime_textures.remove("_ColorMask");
            }
            m.color_mask_png = mask_png;
            // A serialized null _MainTex uses the shader's white default.
            // ParsedBundle's convenience texture fallback can be another slot.
            let null_main=m.mat.as_ref().is_some_and(|mat| mat.slot("_MainTex").is_none_or(str::is_empty));
            // **Which of the four conditions decided the hair's albedo.** The original binds a *null*
            // `_MainTex` on `cf_m_hair_b_01_00` at runtime while we hand over a 1024 texture, and this
            // branch already substitutes the shader's white default for exactly that case -- so the
            // question is never "is the branch missing" but "which field kept it from firing". One line,
            // four fields, because any one of them alone reads as the answer (2026-12-12).
            // **And the entry line below is what tells "the condition was false" from "this function is
            // not on the card's path at all".** A missing `HAIRALBEDO` alone cannot: the fifth way an
            // instrument stays silent is that the code producing it never ran this pass. Reading the code
            // instead gives a plausible answer derived from two unverified conditions (2026-12-12).
            let slot_name = m.mat.as_ref().and_then(|mat| mat.slot("_MainTex")).unwrap_or("-").to_owned();
            crate::profile::line(format!(
                "ok-extract: HAIRALBEDO part={} material={} null_main={null_main} main_from_me={main_from_me} \
                 slot_name={slot_name} had_png={} (substitute fires when had_png=false or null_main && !main_from_me)",
                m.name, m.mat.as_ref().map_or("-", |mat| mat.name.as_str()),
                m.texture_png.as_ref().map_or(0, Vec::len)));
            if m.texture_png.is_none() || (null_main && !main_from_me) {
                m.texture_png=crate::unity::solid_png([1.0;4],8,8);
            }
            return Some(m);
        }
        // The native glasses shader declares a white _MainTex default.
        // A null texture is valid, and _Color4's alpha remains a shader input
        // regardless of whether the renderer came from rendAlpha or ME shader swap.
        let is_glasses = shader == "koikano/main_clothes_item_glasses"
            || shader == "shader forge/toon_glasses_lod0";
        if is_glasses {
            // Preserve native inputs separately from the legacy preview bake.
            for (key, color) in color_key.iter().zip(cols.iter()) {
                set_material_color(&mut m, key, *color);
            }
            set_material_color(&mut m, "_Color4", cols[3]);
            let null_main = m.mat.as_ref().is_some_and(|mat| mat.slot("_MainTex").is_none_or(str::is_empty));
            let native_main = if null_main && !main_from_me {
                crate::unity::solid_png([1.; 4], 1, 1)
            } else if main_from_me {
                m.texture_png.clone().or_else(|| crate::unity::solid_png([1.; 4], 1, 1))
            } else {
                m.texture_png.as_deref().and_then(flip_png_v).or_else(|| m.texture_png.clone()).or_else(|| crate::unity::solid_png([1.; 4], 1, 1))
            };
            if let Some(png) = native_main { m.shader_extra_textures.insert("_MainTex".into(), png); }
            let png = if null_main && !main_from_me { None } else { m.texture_png.as_deref() };
            m.texture_png = bake_accessory_glass_color(png, cols[3]);
            return Some(m);
        }
        // From here on the colours are in the texture, or nowhere: not in the material.
        crate::live_hair::mark(&mut m, 0, [None, None, None, hairs[3], hairs[4]]);
        let Some(png) = m.texture_png.clone() else {
            return Some(m);
        };
        let cols4 = [cols[0], cols[1], cols[2], [1.0, 1.0, 1.0, 1.0]];
        // ME PNGs and static bundle textures have opposite row directions.
        // Bake in the albedo's space: either mixed-source ordering must align
        // the mask, while two textures from the same source stay unchanged.
        let aligned_mask = if main_from_me != mask_from_me {
            mask_png.as_deref().and_then(flip_png_v)
        } else {
            None
        };
        let bake_mask = aligned_mask.as_deref().or(mask_png.as_deref());
        // No ColorMask: the shader samples black, so albedo stays the texture.
        // Do not invent a multiply. `rendAlpha` is `_Color4`, not the mask.
        let tinted = if role == 2 {
            crate::unity::tint_png(&png, cols[3])
        } else if is_native_hair_shader(&shader) || m.hair_shader_hint {
            // Renderer groups decide which colours ChangeAccessoryColor writes;
            // the material shader decides how its ColorMask combines them.
            // Many mod bundles omit the external shader asset, leaving its
            // name unresolved. ChaCustomHairComponent.rendHair then provides
            // the game's own hair-renderer classification.
            crate::unity::hair_get_diffuse(&png, bake_mask, cols[0], cols[1], cols[2])
        } else if let Some(mask_png) = bake_mask {
            apply_clothes_color_mask(&png, mask_png, cols4, &[])
        } else {
            None
        };
        if std::env::var("OK_ACCCOLOR").is_ok() {
            eprintln!(
                "ok-extract: ACCCOLOR {} role={} hair={} rendAcc={} match={:?} cols={:?} before={:?} after={:?}",
                m.name,
                role,
                in_custom_hair,
                in_rend_acc,
                hac.map(|h| h.color_match),
                cols4,
                png_mean(&png),
                tinted.as_deref().and_then(png_mean)
            );
        }
        if let Some(t) = tinted {
            // (rendAlpha's is its own colour)
            if role != 2 && hairs[..3].iter().any(Option::is_some) {
                let by_hair = is_native_hair_shader(&shader) || m.hair_shader_hint;
                crate::live_hair::baked(&mut m, &t, &png, bake_mask, std::array::from_fn(|i| hairs[i].map(|f| (0, f)).ok_or(cols[i])), by_hair);
            }
            m.texture_png = Some(t);
        }
        scale_studio_item_alpha(&mut m,&shader);
        Some(m)
    };
    use rayon::prelude::*;
    let drained: Vec<ExtractedMesh> = meshes.drain(..).collect();
    *meshes = crate::oklib::pack_parallel(|| drained.into_par_iter().filter_map(colour).collect());
}

/// Material Editor copies the source material, switches its shader, then
/// applies numeric properties. `main_item_studio_alpha` multiplies the
/// sampled alpha by `_alpha`; preserving the copied texture alone made
/// translucent hair overlays appear as solid sheets.
pub(crate) fn scale_studio_item_alpha(m: &mut ExtractedMesh, shader: &str) {
    if !shader.contains("main_item_studio_alpha") { return; }
    let alpha = m.mat.as_ref().and_then(|mat| mat.float("_alpha")).unwrap_or(1.0);
    if alpha < 1.0 {
        if let Some(png) = m.texture_png.take() {
            m.texture_png = crate::unity::scale_png_alpha(&png, alpha).or(Some(png));
        }
    }
}

pub(crate) fn bake_accessory_glass_color(png: Option<&[u8]>, color: [f32; 4]) -> Option<Vec<u8>> {let _spot=crate::profile::spot("glass_color");
    let mut image = match png {
        Some(bytes) => crate::teximg::load_from_memory(bytes).ok()?.into_rgba8(),
        None => image::RgbaImage::from_pixel(1, 1, image::Rgba([255; 4])),
    };
    for pixel in image.pixels_mut() {
        for i in 0..4 {
            pixel[i] = (pixel[i] as f32 * color[i].clamp(0., 1.)).round() as u8;
        }
    }
    crate::teximg::encode_rgba_owned(image)
}

/// Card accessory colours for a KKEx resolve property (slot index), if any.
pub(crate) fn accessory_colors(card: &CardInfo, property: &str) -> Option<[[f32; 4]; 4]> {
    let slot = accessory_slot_from_property(property)?;
    let a = card.accessory.get(slot)?;
    Some([a.color, a.color2, a.color3, a.color4])
}

#[allow(dead_code)]
pub(crate) fn acc_tint_for(color: [f32; 4]) -> Option<[f32; 4]> {
    if (color[0] - 1.0).abs() < 0.02
        && (color[1] - 1.0).abs() < 0.02
        && (color[2] - 1.0).abs() < 0.02
    {
        None
    } else {
        Some(color)
    }
}

#[cfg(test)]
mod tess_displacement_tests {
    use super::{displace_along_normals, xukmi_tess_constant};
    use std::collections::HashMap;

    /// Alice's suit legs and socks (2026-12-02): xukmi/MainAlphaPlusTess `_DisplaceFull` 1 `_DisplaceMultiplier` 0.02,
    /// MainOpaquePlusTess 1 / 0.05: 0.0002 and 0.0005 out along the normal, the socks 0.0003 in front. Reverse: make
    /// xukmi_tess_constant return None (or drop the move in displace_along_normals) and these fail.
    #[test]
    fn plus_tess_moves_vertices_out_by_the_constant_displacement() {
        let floats = |full: f32, mult: f32| HashMap::from([("_DisplaceFull".to_string(), full), ("_displacemultiplier".to_string(), mult)]);
        let suit = xukmi_tess_constant("xukmi/MainAlphaPlusTess", &floats(1., 0.02)).unwrap();
        let socks = xukmi_tess_constant("xukmi/MainOpaquePlusTess", &floats(1., 0.05)).unwrap();
        assert!((suit - 0.0002).abs() < 1e-9 && (socks - 0.0005).abs() < 1e-9, "{suit} {socks}");
        // Not a tessellation shader, or nothing to displace: no change.
        assert_eq!(xukmi_tess_constant("xukmi/MainAlphaPlus", &floats(1., 0.02)), None);
        assert_eq!(xukmi_tess_constant("Shader Forge/main_alpha", &floats(1., 0.02)), None);
        assert_eq!(xukmi_tess_constant("xukmi/MainAlphaPlusTess", &floats(0., 0.02)), None);
        assert_eq!(xukmi_tess_constant("xukmi/MainAlphaPlusTess", &HashMap::new()), None);
        let mut mesh = crate::unity::ExtractedMesh { positions: vec![[1., 2., 3.], [0., 0., 0.]], normals: vec![[0., 0., 2.], [3., 0., 0.]], ..Default::default() };
        displace_along_normals(&mut mesh, socks);
        assert_eq!(mesh.positions, vec![[1., 2., 3. + socks], [socks, 0., 0.]]);
    }
}

#[cfg(test)]
mod clothes_selection_tests {
    use crate::list::{ChaListCatalog, ListEntry};

    fn entry(category_no: i32, id: i32, name: &str) -> ListEntry {
        ListEntry { category_no, id, name: name.into(), ..Default::default() }
    }

    /// C041 outfit 2 (2026-11-29): the top `kks.co_top_70` id 343 loses its GUID to a StripAll migration. The vanilla
    /// list has no top 343 but has the head accessory 122/343; a mod lists top 105/343. The top slot must take the
    /// mod's top, as Sideloader does, never the accessory from another category.
    #[test]
    fn clothing_slot_without_archive_stays_in_its_category() {
        let mut vanilla = ChaListCatalog::default();
        vanilla.insert_all(vec![entry(122, 343, "seal head accessory")]);
        let mut mods = ChaListCatalog::default();
        mods.insert_all(vec![entry(105, 343, "jacket")]);
        let mut card = crate::card::CardInfo::default();
        card.clothes_ids = vec![343, 0, 0, 0, 0, 0, 0, 0, 0];
        let picked = super::select_card_clothes(&card, 1, &vanilla, &mods, &std::collections::HashMap::new());
        assert_eq!(picked[0].as_ref().map(|(e, guid, _)| (e.category_no, e.name.as_str(), guid.as_str())), Some((105, "jacket", "")));
        // Nothing in the slot's category anywhere: the slot stays empty rather than borrowing the accessory.
        let picked = super::select_card_clothes(&card, 1, &vanilla, &ChaListCatalog::default(), &std::collections::HashMap::new());
        assert!(picked[0].is_none());
    }

    /// C041's bikini (2026-11-29): MaterialEditor switches BT40_48 to xukmi/MainOpaquePlus and gives it a pink
    /// `_ReflectCol`. The Forge stand-in is marked for the reader's MainOpaquePlus program; without the colour, or with
    /// another shader, the material is left exactly as it was.
    #[test]
    fn main_opaque_plus_mark_needs_the_switch_and_a_reflection_colour() {
        use crate::accessories::{apply_me_shader, mark_main_opaque_plus, MAIN_OPAQUE_PLUS_MARK};
        use crate::material_editor::{me_object_type, me_slot};
        let (role, property) = ("clothes_bra", Some("outfit1.clothes2"));
        let (object, slot) = (me_object_type(role).unwrap(), me_slot(role, property).unwrap());
        let mesh = || crate::unity::ExtractedMesh { name: "Bra_40_48".into(), positions: vec![[0.; 3]],
            mat: Some(crate::unity::MeshMaterial { name: "BT40_48".into(), shader: "Shader Forge/main_opaque".into(), ..Default::default() }),
            ..Default::default() };
        let key = (object, 1, slot, crate::card::me_mat_key("BT40_48"));
        let switch_to = |shader: &str| -> crate::card::MeShaderMap { [(key.clone(), (shader.to_string(), None))].into_iter().collect() };
        let pink: crate::card::MeColorMap = [((object, 1, slot, key.3.clone(), "reflectcol".to_string()), [0.93, 0.61, 0.66, 1.0])].into_iter().collect();
        let game = std::path::Path::new("X:/NoGame");
        let marked = |shaders: &crate::card::MeShaderMap, colors: &crate::card::MeColorMap| {
            let mut m = mesh();
            apply_me_shader(game, Some(shaders), 1, role, property, &mut m);
            mark_main_opaque_plus(Some(shaders), Some(colors), 1, role, property, &mut m);
            let mat = m.mat.unwrap();
            (mat.shader, mat.floats.get(MAIN_OPAQUE_PLUS_MARK).copied())
        };
        assert_eq!(marked(&switch_to("xukmi/MainOpaquePlus"), &pink), ("Shader Forge/main_opaque".to_string(), Some(1.0)));
        assert_eq!(marked(&switch_to("xukmi/MainOpaquePlus"), &Default::default()).1, None);
        assert_eq!(marked(&switch_to("xukmi/MainAlphaPlus"), &pink).1, None);
    }
}
#[cfg(test)]
mod me_shader_recording_tests {
    /// Every answer this question gets must land in the card being recorded, including the ones the early branches
    /// give. Two of those branches read MaterialEditor's shader resources out of the installation
    /// (`kks_decomp\plugins\KKS_Plugins\KKS_MaterialEditor`), and they used to return without recording: the card
    /// then had no answer, and its own strict open -- which sees a different copy of those resources, or none --
    /// failed with `okLt me-shader <shader>` (demo_C050, 2026-11-30). This test takes the simplest of those early
    /// paths (no installation at all, so the defaults cannot be read) and asks only that the answer was written down.
    #[test]
    fn an_early_answer_is_still_recorded_for_the_card() {
        let root = std::env::temp_dir().join("ok-me-shader-recording-no-such-game");
        crate::tree_answers::begin(&root);
        let answered = super::me_shader_registration_now(&root, "xukmi/EyewPlusTess");
        let payload = crate::tree_answers::end().expect("answers encoded");
        let table = crate::tree_answers::parse_payload(&payload).expect("answers readable");
        let recorded: (bool, Option<bool>) = table.get(&("me-shader".to_owned(), b"xukmi/eyewplustess".to_vec()))
            .and_then(|v| bincode::deserialize(v).ok())
            .expect("the card carries an answer for this shader");
        assert_eq!(recorded, answered, "the recorded answer is the one the open used");
    }
}

/// The `xukmi/*` shader names whose MaterialEditor switch we honour, because the UE side has its own
/// program for each. Kept pinned to that side by
/// `me_shader_xukmi_gate_tests::the_two_hand_written_lists_have_not_drifted_apart`: the names here and
/// the names `KKRuntimeSharedMaterial.cpp` compares against must agree in BOTH directions, because the
/// drift measured on 2026-12-11 went both ways (`EyeWPlus` had a UE recipe while this side refused it;
/// `MainAlphaPlus` is accepted here while UE has no program of its own for it).
pub(crate) const XUKMI_WITH_UE_PROGRAM: &[&str] = &["xukmi/MainItemPlus", "xukmi/EyeWPlus"];

/// Accepted without a UE program of its own, by a named stand-in recipe (`why=xukmi-standin`). Each entry
/// is an exception to the gate above, and the gate also pins the exception the other way: a name here that
/// *gains* a UE program must be moved to `XUKMI_WITH_UE_PROGRAM`, or the exception goes stale in silence.
pub(crate) const XUKMI_STANDIN: &[&str] = &["xukmi/MainAlphaPlus"];

#[cfg(test)]
mod xukmi_stand_in_family_tests {
    use super::{is_eye_white_shader, xukmi_forge_stand_in, EYE_WHITE_SHADERS};
    /// **A stand-in must keep the part in the family its prefab shader put it in.** c07's
    /// `cf_m_sirome_00` asks for `xukmi/MainAlphaPlus` over `Shader Forge/toon_eyew_lod0`; standing in
    /// with the generic `main_alpha` dropped it out of UE's `IsEyeWhite` set, taking the eye-white
    /// ordering fix and the eye-white shading with it.
    ///
    /// **The assertion is the invariant, not today's choice of name.** "An eye white stands in as
    /// `toon_eyew_lod0`" is one way to satisfy it; if `xukmi/MainAlphaPlus` ever gets a UE program of its
    /// own, the right answer becomes that name instead, and a test pinned to `toon_eyew_lod0` would fail
    /// the correct fix. So this pins **the stand-in does not leave the family** (2026-12-12).
    ///
    /// Reverse-armed: delete the `is_eye_white_shader(was)` line in `xukmi_forge_stand_in` and the first
    /// assertion goes red (the stand-in becomes `Shader Forge/main_alpha`, which is not an eye white).
    #[test]
    fn a_stand_in_over_an_eye_white_shader_stays_an_eye_white_shader() {
        // Every name on the list, in either spelling: whatever we stand in with must still be an eye white.
        for name in EYE_WHITE_SHADERS.iter().map(|n| n.to_string())
            .chain(EYE_WHITE_SHADERS.iter().map(|n| n.to_uppercase()))
        {
            let stood_in = xukmi_forge_stand_in("xukmi/MainAlphaPlus", &name)
                .expect("an eye white must get a stand-in");
            assert!(is_eye_white_shader(stood_in), "{name} stood in as {stood_in}, which is not an eye white");
        }
        // And a part that was NOT an eye white keeps the family stand-in it always had.
        assert_eq!(xukmi_forge_stand_in("xukmi/MainAlphaPlus", "Shader Forge/main_alpha"),
            Some("Shader Forge/main_alpha"));
        assert_eq!(xukmi_forge_stand_in("xukmi/MainOpaquePlus", "Shader Forge/main_opaque"),
            Some("Shader Forge/main_opaque"));
        // The list is spelled out for this reason: a substring gate would take a mod's eyewear with it.
        assert!(!is_eye_white_shader("mymod/my_eyewear"));
        assert!(!is_eye_white_shader("shader forge/toon_eye_lod0"));
    }
}

mod me_shader_xukmi_gate_tests {
    /// Both forms the UE side writes the comparison in (`Shader==TEXT("x")` and
    /// `Shader.Equals(TEXT("x"),ESearchCase::IgnoreCase)`). A rewrite into a table or a loop makes this find
    /// nothing -- and a parser that finds nothing must FAIL, not pass vacuously, so the count and the anchors
    /// below are asserted before any set comparison (reverse-armed 2026-12-11: breaking the match token makes
    /// this test red with "parsed only 0 names", it does not pass).
    /// A name we bind under that **no declaration table declares** is a write into nothing: the value travels, and
    /// reaches no shader. Measured twice in one place 2026-12-11 (`_NormalDetailScale`, `_NormalDetail_ST`, both
    /// live: 22-33 parts a card carry a non-zero detail scale, ME overriding it to 1.5 on c01's body), and c06 is
    /// its mirror from the other side (the game writes `_Color`, `Forge/main_alpha` does not declare it).
    ///
    /// Scope is deliberate: this gate pins **the detail-normal trio** (`_NormalMapDetail`, its `_ST`, its scale),
    /// not every bound name -- enumerating all of them is the candidate class fix, not this cut.
    ///
    /// Supported spellings of the UE side, so a rewrite does not make this find nothing silently:
    /// `SkinScalar(TEXT("x"),...)`, `SkinColor(TEXT("x"),...)`, `SkinTexture(TEXT("x"),...)`. The parse must find
    /// all three members or FAIL -- a gate that parsed nothing passes vacuously, which is the no-op this project
    /// has met four times (reverse-armed 2026-12-11: renaming the binder tokens makes this red, not green).
    #[test]
    fn the_detail_normal_bindings_use_names_our_tables_declare() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let actor = root.join("Plugins/KKUnityBundle/Source/KKUnityBundle/Private/KKPreviewActor.cpp");
        let src = std::fs::read_to_string(&actor)
            .unwrap_or_else(|e| panic!("the UE binding site is this gate's other half: {} ({e})", actor.display()));
        // Names bound by the three skin binders, each paired with the field it carries.
        let mut bound: Vec<(String, String)> = Vec::new();
        for line in src.lines() {
            for binder in ["SkinScalar(TEXT(\"", "SkinColor(TEXT(\"", "SkinTexture(TEXT(\""] {
                let mut rest = line;
                while let Some(at) = rest.find(binder) {
                    rest = &rest[at + binder.len()..];
                    let Some(end) = rest.find('"') else { continue };
                    let name = rest[..end].to_string();
                    // After the name comes `")` -- `TEXT(...)`'s own paren -- and then the argument up to the
                    // binder's `)`. Splitting before stripping that prefix yields an empty argument for every
                    // binding (caught by the liveness assert below on first run, 2026-12-11).
                    let after = &rest[end..];
                    let after = after.strip_prefix("\")").unwrap_or(after);
                    let arg = after.split(')').next().unwrap_or("").to_string();
                    bound.push((name, arg));
                }
            }
        }
        assert!(bound.len() >= 20, "parsed only {} bound names from {} -- the checks below would pass \
            vacuously, so the parser is what is broken", bound.len(), actor.display());
        // The trio, found by the data each carries (not by the name, which is what is under test).
        let found = |needle: &str| -> String {
            bound.iter().find(|(_, arg)| arg.contains(needle)).map(|(n, _)| n.clone())
                .unwrap_or_else(|| panic!("no binding carries `{needle}` any more: either the detail normal stopped \
                    being delivered, or the binder was rewritten -- both need a human, not a green test"))
        };
        let trio = [
            found("ShadowParams.NormalDetailTex"),
            found("ShadowParams.NormalDetailST"),
            found("View.normal_detail_scale"),
        ];
        // Our own declaration tables: every `SharedShaders/*.inl` under Plugins.
        let mut declared = String::new();
        let mut tables = 0usize;
        for plugin in std::fs::read_dir(root.join("Plugins")).expect("Plugins/ is readable").flatten() {
            let mut stack = vec![plugin.path()];
            while let Some(dir) = stack.pop() {
                let Ok(entries) = std::fs::read_dir(&dir) else { continue };
                for e in entries.flatten() {
                    let p = e.path();
                    if p.is_dir() { stack.push(p); }
                    else if p.extension().is_some_and(|x| x == "inl")
                        && p.parent().is_some_and(|d| d.ends_with("SharedShaders")) {
                        if let Ok(t) = std::fs::read_to_string(&p) { declared.push_str(&t); tables += 1; }
                    }
                }
            }
        }
        assert!(tables >= 10, "found only {tables} declaration tables -- the lookup below would say \
            \"not declared\" about everything, so the scan is what is broken");
        // **The second half of the invariant -- the half I had wrong on 2026-12-11.** A name bound here need not be
        // a declared uniform: the skin recipe first translates `SkinPart.Values` through the Keys[] -> Targets[]
        // table in `KKRuntimeSharedMaterial.cpp`, so a *transport* name is correct precisely when it is a Keys[]
        // entry (`_NormalDetailScale`, `_NormalDetail_ST`, `_LineTexOn`, ...). I renamed two of them to their
        // declared targets because the tables declared neither -- which **dropped both values**, since `FindValue`
        // only ever searches the translated map. The gate therefore accepts either side of that pipe and fails only
        // on a name in **neither**; that one really does reach nothing.
        let shared = root.join("Plugins/KKRuntimePose/Source/KKRuntimePose/Private/KKRuntimeSharedMaterial.cpp");
        let recipe = std::fs::read_to_string(&shared)
            .unwrap_or_else(|e| panic!("the translation table is this gate's other half: {} ({e})", shared.display()));
        // **Every** Keys[] table, not the first one: this file has two (one per property group), and taking only
        // the first parsed 8 of the 23 transport names -- the liveness assert caught that on the first run.
        let keys_tables: Vec<&str> = recipe.lines().filter(|l| l.contains("const TCHAR* Keys[]")).collect();
        assert!(!keys_tables.is_empty(), "`const TCHAR* Keys[]` is gone from {}: the transport names are \
            translated somewhere else now (or not at all), and this gate no longer knows where", shared.display());
        let transport: Vec<&str> = keys_tables.iter().flat_map(|table| {
            table.match_indices("TEXT(\"").map(move |(i, _)| {
                let rest = &table[i + 6..];
                &rest[..rest.find('"').unwrap_or(0)]
            })
        }).collect();
        assert!(transport.len() >= 10,
            "parsed only {} transport keys -- the acceptance below would be vacuous in the other direction",
            transport.len());
        for name in &trio {
            let declared_here = declared.contains(&format!("TEXT(\"{name}\")"));
            let transported = transport.contains(&name.as_str());
            assert!(declared_here || transported,
                "`{name}` is bound at KKPreviewActor.cpp but it is **neither** a declared uniform nor a Keys[] \
                 transport name in KKRuntimeSharedMaterial.cpp: the value travels and reaches no shader. Bind the \
                 transport name that table translates, or the declared name -- do not add a declaration to make \
                 this green.");
        }
    }

    fn ue_compared_shader_names() -> Vec<String> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../Plugins/KKRuntimePose/Source/KKRuntimePose/Private/KKRuntimeSharedMaterial.cpp");
        let src = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("the UE recipe table is this gate's other half and could not be read: {} ({e})", path.display()));
        let mut out = Vec::new();
        for line in src.lines() {
            if !line.contains("AdditionalShader") { continue; }
            let mut rest = line;
            while let Some(at) = rest.find("TEXT(\"") {
                rest = &rest[at + 6..];
                if let Some(end) = rest.find('"') { out.push(rest[..end].to_string()); }
            }
        }
        out
    }

    #[test]
    fn the_two_hand_written_lists_have_not_drifted_apart() {
        let compared = ue_compared_shader_names();
        // Liveness: a parser that found nothing (or almost nothing) is broken, not evidence of agreement.
        assert!(compared.len() >= 20, "parsed only {} names out of the UE recipe table -- the comparison \
            below would pass vacuously, so the parser is what is broken: {compared:?}", compared.len());
        for anchor in ["KKUTS", "xukmi/EyeWPlus", "KKUSSitem"] {
            assert!(compared.iter().any(|n| n == anchor),
                "anchor {anchor:?} missing from the parsed UE names -- the parser no longer matches how that \
                file is written ({} names parsed)", compared.len());
        }
        let ue: std::collections::BTreeSet<&str> = compared.iter()
            .filter(|n| n.starts_with("xukmi/")).map(String::as_str).collect();
        let ours: std::collections::BTreeSet<&str> = super::XUKMI_WITH_UE_PROGRAM.iter()
            .chain(super::XUKMI_STANDIN).copied().collect();
        let ue_only: Vec<&str> = ue.difference(&ours).copied().collect();
        let ours_only: Vec<&str> = ours.difference(&ue).copied().collect();
        // The stand-in exceptions are the only names allowed to be ours-only, and each must still need the
        // exception: one that gained a UE program has to move, or this gate stops meaning anything.
        let undeclared: Vec<&str> = ours_only.iter().copied()
            .filter(|n| !super::XUKMI_STANDIN.contains(n)).collect();
        let stale: Vec<&str> = super::XUKMI_STANDIN.iter().copied().filter(|n| ue.contains(n)).collect();
        assert!(ue_only.is_empty() && undeclared.is_empty() && stale.is_empty(),
            "the two hand-written lists have drifted apart.\n\
             UE has a program, we refuse the switch: {ue_only:?}\n\
             we accept, UE has no program and it is not a declared stand-in: {undeclared:?}\n\
             declared stand-in that now HAS a UE program (move it): {stale:?}\n\
             UE xukmi names parsed: {ue:?}; ours: {ours:?}");
    }
}

#[cfg(test)]
mod me_shader_game_dimension_tests {
    use std::io::Write;

    /// `me_manifest_sections` is one input read by two consumers: `me_shader_registrations` (the order
    /// MaterialEditorPlugin.LoadXML runs, which Sideloader-skips an archive meant for the other game) and the
    /// `usable` loop in `me_shader_registration_in_tree`. The list's own generation dimension is only *which*
    /// manifest child it reads, so the archive's `<game>` has to be asked per archive -- and the loop did not ask
    /// it at all, while the registrations side asked with its own spelling list and only under `!kk`, so on a
    /// Koikatsu 1 tree it skipped nothing. The discriminator is the two consumers' answers about one archive, not
    /// reading the code: on a Koikatsu 1 tree a Sunshine-only archive must be out of both.
    #[test]
    fn an_archive_for_the_other_game_is_out_of_both_consumers() {
        let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let package = |mods: &std::path::Path| {
            let path = mods.join("kks_only.zipmod");
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            zip.start_file("manifest.xml", zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored)).unwrap();
            write!(zip, "<manifest schema-ver=\"1\"><guid>test.kksonly</guid><game>Koikatsu Sunshine</game>\
                <MaterialEditor><Shader Name=\"test/OnlyKKS\" AssetBundle=\"chara/onlykks.unity3d\"/></MaterialEditor>\
                </manifest>").unwrap();
            zip.finish().unwrap();
            path
        };
        // A Koikatsu 1 installation as `is_kk_installation` tells one: `Koikatu.exe`, no `KoikatsuSunshine.exe`.
        let kk_root = std::env::temp_dir().join(format!("ok-me-game-dim-kk-{unique}"));
        std::fs::create_dir_all(kk_root.join("mods")).unwrap();
        std::fs::write(kk_root.join("Koikatu.exe"), b"").unwrap();
        let kk_zip = package(&kk_root.join("mods"));
        assert!(crate::is_kk_installation(&kk_root), "the fixture is a Koikatsu 1 installation");

        // The shared input: the section is in the list (`MaterialEditor` is read for both generations).
        let sections = super::me_manifest_sections(&kk_root);
        assert!(sections.iter().any(|(z, s)| *z == kk_zip && s.contains("test/OnlyKKS")),
            "the archive's MaterialEditor section is in the list both consumers read");
        // Consumer one: nothing to run -- the archive names only Sunshine.
        assert!(super::me_shader_registrations(&kk_root, "test/OnlyKKS").is_empty(),
            "a Sunshine-only archive registers nothing on a Koikatsu 1 tree");
        // Consumer two: the same archive, through the predicate the `usable` loop now consults before reading it.
        assert!(!super::zipmod_for_game(&kk_zip, true), "and the tree loop skips the same archive");

        // Exercised and benign, so the filter is not blanket: on a Sunshine tree that archive is in for both.
        let kks_root = std::env::temp_dir().join(format!("ok-me-game-dim-kks-{unique}"));
        std::fs::create_dir_all(kks_root.join("mods")).unwrap();
        std::fs::write(kks_root.join("KoikatsuSunshine.exe"), b"").unwrap();
        let kks_zip = package(&kks_root.join("mods"));
        assert!(!crate::is_kk_installation(&kks_root), "the second fixture is a Sunshine installation");
        assert!(super::zipmod_for_game(&kks_zip, false), "the same archive is for this generation");
        assert_eq!(super::me_shader_registrations(&kks_root, "test/OnlyKKS").len(), 1,
            "and its registration is the one that stands there");

        let _ = std::fs::remove_dir_all(&kk_root);
        let _ = std::fs::remove_dir_all(&kks_root);
    }
}

#[cfg(test)]
mod clothing_unlocker_rows {
    use super::*;

    fn row() -> ListEntry {
        let mut e = ListEntry { category_no: 107, id: 300, name: "x".into(), ..Default::default() };
        e.extra.insert("Coordinate".into(), "2".into());
        e.extra.insert("notbra".into(), "1".into());
        e.extra.insert("HideShorts".into(), "1".into());
        e.extra.insert("Kind".into(), "2".into());
        e
    }

    /// **A migration to a GUID this open cannot place falls back to what the card wrote** (Sideloader migrates only
    /// when the new GUID's manifest is loaded). An OK card holds its top under `kks.trial.clothes`; the open migrates
    /// it to `kks.backport.clothes`, which the card has no answer for. Reverse: make `unmigrated_placement` return
    /// `None` -- the first assertion goes red.
    #[test]
    fn an_unplaced_migration_target_falls_back_to_the_written_guid() {
        // `guid_path` places only an archive that is a file.
        let dir = std::env::temp_dir().join(format!("ok-unmigrated-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let trial = dir.join("trial.zipmod");
        std::fs::write(&trial, b"x").unwrap();
        let mut index = std::collections::HashMap::new();
        index.insert("kks.trial.clothes".to_string(), trial.clone());
        let resolve = |from: Option<&str>| crate::card::ResolveInfo { mod_id: "kks.backport.clothes".into(), slot: 307,
            local_slot: 0, property: "outfit0.ChaFileClothes.ClothesTop".into(), category_no: 105, name: String::new(),
            migrated_from: from.map(str::to_owned), slot_before_migration: from.map(|_| 307), by_number: false };
        let r = resolve(Some("kks.trial.clothes"));
        assert_eq!(unmigrated_placement(&r, &index), Some(("kks.trial.clothes".into(), 307, trial.clone())));
        let plain = resolve(None);
        assert_eq!(unmigrated_placement(&plain, &index), None, "a resolve that was not migrated has nothing to go back to");
        index.clear();
        assert_eq!(unmigrated_placement(&r, &index), None, "nor one whose written GUID is not placed either");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// **An unlocked outfit's rows answer `Coordinate`, `NotBra` and `HideShorts` with "0"**, as the plugin's
    /// `GetInfo` postfix does (KeyType 8/46/106), whatever case the list spelled the key in; nothing else changes, and
    /// a locked outfit keeps its row. Klukai's `スカートワンピース` (`Coordinate` 2) then no longer hides her shorts.
    /// Reverse: drop the `insert` in `apply_clothing_unlocker` -- `Coordinate` reads "" and the test goes red.
    #[test]
    fn an_unlocked_outfit_reads_zero_for_the_three_keys() {
        let mut card = CardInfo::default();
        let mut e = row();
        apply_clothing_unlocker(&card, &mut e);
        assert_eq!((e.info("Coordinate"), e.info("NotBra"), e.info("HideShorts")), ("2".into(), "1".into(), "1".into()),
            "a locked outfit keeps its row");
        card.clothing_unlocked = true;
        apply_clothing_unlocker(&card, &mut e);
        assert_eq!((e.info("Coordinate"), e.info("NotBra"), e.info("HideShorts")), ("0".into(), "0".into(), "0".into()));
        assert_eq!(e.info("Kind"), "2", "other keys are untouched");
    }
}
