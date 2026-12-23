//! **Another kind of the body page, shown without opening the card again** (the user, 2026-12-23: no setting of the face or
//! the body may load the model again). What the picked list row draws is read here by the functions an open reads it with;
//! `live_body.rs` puts it on. The card is written behind it with `apply`'s own patch, so what is saved is what a pick
//! always saved. The face's half is `live_kind.rs`.
use super::*;
use crate::{body_paint::{Bounds, PaintTexture}, list::ListEntry, live_body::{Detail, From, Kind, Over, Row, What}};
use std::sync::{Arc, Mutex};

/// Read kinds, newest last: textures of the installation, whoever wears them. Never anything of a card.
static READ: Mutex<Vec<(String, Arc<What>)>> = Mutex::new(Vec::new());
const KEPT_BYTES: usize = 192 << 20;
/// The position presets met, by the row naming them, and each root's paint mask.
static PLACES: Mutex<BTreeMap<String, Option<Bounds>>> = Mutex::new(BTreeMap::new());
static MASKS: Mutex<BTreeMap<PathBuf, Option<Arc<PaintTexture>>>> = Mutex::new(BTreeMap::new());

fn already(name: &str) -> Option<Arc<What>> {
    let mut all = READ.lock().unwrap_or_else(|e| e.into_inner());
    let at = all.iter().position(|(n, _)| n == name)?;
    let hit = all.remove(at);
    all.push(hit);
    all.last().map(|(_, what)| what.clone())
}
fn layer(target: &str) -> Option<usize> { target.strip_prefix("bodypaint_layout").or_else(|| target.strip_prefix("bodypaint"))?.parse().ok().filter(|i| *i < 2) }

/// `key`: the item, "" for none, "=" for the row the card itself names (a paint worn at no opacity was not read when she was
/// opened). `wait` false: only what is read already, for the game thread. Err: not a pick this can show -- the caller opens
/// the card again, as it always did.
pub(crate) fn read(root: &Path, cache: &Path, target: &str, key: &str, from: &From, worn: &[(i32, usize, u32)], wait: bool) -> Result<Kind, String> {
    if let Some(outfit) = target.strip_prefix("overlays:") {
        if !wait { return Err("not read yet".into()); }
        return overlays(key, outfit.parse().map_err(|_| "no such outfit")?, worn);
    }
    let paint = layer(target).filter(|_| !target.contains("layout"));
    let own = if key == "=" { paint.map(|i| &from.paints[i]) } else { None };
    let name = format!("{}|{:?}|{}|{target}|{key}|{own:?}", root.display(), from.kk, from.encoded);
    let place = paint.map(|i| (format!("{}|{:?}|{:?}", root.display(), from.kk, from.layouts[i]), &from.layouts[i]));
    let of = from.kk.as_deref().unwrap_or(root);
    // As `clear_material_conflicts` takes them out of the card.
    let uncovers = [!target.contains("layout") && target != "underhair", target == "body_detail"];
    if let Some(what) = already(&name) {
        let Some((place, _)) = &place else { return Ok(Kind { overlays: Vec::new(), uncovers, what, bounds: None, mask: None }) };
        let bounds = PLACES.lock().unwrap_or_else(|e| e.into_inner()).get(place).copied();
        let mask = MASKS.lock().unwrap_or_else(|e| e.into_inner()).get(of).cloned();
        if let (Some(bounds), Some(mask)) = (bounds, mask) { return Ok(Kind { overlays: Vec::new(), uncovers, what, bounds, mask }); }
    }
    if !wait { return Err("not read yet".into()); }
    let t = targets().into_iter().find(|t| t.key == target).ok_or("unknown appearance target")?;
    if !matches!(t.category, 3 | 420..=424) || t.section != "body" { return Err(format!("{target} is not a kind the body can show live")); }
    // Reading for no open: an original card's open beside this one must not decide what the library answers.
    let _no_open = crate::oklib::library_reads_of_no_open();
    let items = catalog(root, cache)?;
    if let Some(kk) = &from.kk { crate::oklib::ensure_library(kk)?; }
    let entry = |item: &Item| {
        let mut entry = item.entry.clone();
        if !item.source.is_empty() { entry.extra.entry("__zip".into()).or_insert_with(|| item.source.clone()); return Some(entry); }
        // A Koikatsu 1 card is drawn from its own game's rows (both games name them alike; what is in them differs).
        match &from.kk { Some(own) => super::live_kind::own_row(own, entry.category_no, entry.id), None => Some(entry) }
    };
    let named = |category: i32, row: &Row| find_current_item(&items, category, row.id, row.resolve.as_ref()).2;
    // No item: the card stores 0, and row 0 is looked up like any other where the original does.
    let item = match own {
        Some(row) => Some(named(t.category, row).ok_or("the card's own row is not in the lists here")?),
        None if key.is_empty() => items.iter().find(|i| i.entry.category_no == t.category && i.source.is_empty() && i.entry.id == 0),
        None => Some(items.iter().find(|i| i.key == key && i.entry.category_no == t.category).ok_or("no such item")?),
    };
    if item.is_some_and(|i| !i.source.is_empty() && i.guid.is_empty()) { return Err("the mod has no identity".into()); }
    let what = Arc::new(what(of, &t, item.and_then(entry).as_ref(), from)?);
    let (mut bounds, mut mask) = (None, None);
    if let Some((place, row)) = place {
        bounds = named(3, row).and_then(entry).and_then(|e| crate::body_paint::limits(&e));
        PLACES.lock().unwrap_or_else(|e| e.into_inner()).insert(place, bounds);
        mask = create_material(of).and_then(|(bundle, material)| crate::body_paint::mask(&bundle, &material));
        MASKS.lock().unwrap_or_else(|e| e.into_inner()).insert(of.to_owned(), mask.clone());
    }
    let mut all = READ.lock().unwrap_or_else(|e| e.into_inner());
    all.push((name, what.clone()));
    while all.len() > 1 && all.iter().map(|(_, w)| w.bytes()).sum::<usize>() > KEPT_BYTES { all.remove(0); }
    Ok(Kind { overlays: Vec::new(), uncovers, what, bounds, mask })
}
/// What the skin overlay page changed: the card it wrote (`path`) against what she wears. `overlays:<outfit>`.
fn overlays(path: &str, outfit: i32, worn: &[(i32, usize, u32)]) -> Result<Kind, String> {
    let card = crate::card::parse_card_bytes(&crate::gamefs::read(path).map_err(|e| e.to_string())?, outfit).map_err(|e| e.to_string())?;
    let now = crate::live_body::overlay_marks(&card, outfit);
    let changed: Vec<i32> = now.iter().filter(|m| !worn.contains(m)).chain(worn.iter().filter(|m| !now.contains(m))).map(|m| m.0).collect();
    if changed.iter().any(|kind| *kind > 4) { return Err(format!("overlays of the eyes changed: {changed:?}")); }	// 2 and 4: her face's, live_kind.rs
    let layer = |kind| crate::clothes_texture::ksox_overlay_png(&card, outfit, kind);
    let what = if !changed.iter().any(|kind| matches!(kind, 1 | 3)) { What::Nothing } else { What::Overlays([layer(3), layer(1)]) };
    Ok(Kind { overlays: now, uncovers: [false; 2], what: Arc::new(what), bounds: None, mask: None })
}
/// The body's create material, as `base_bundles_stage` reads it.
fn create_material(root: &Path) -> Option<(Arc<crate::unity::ParsedBundle>, crate::unity::MeshMaterial)> {
    let bundle = crate::unity::parse_bundle_cached(crate::gamefs::read_source(root.join("abdata/chara/mm_base.unity3d")).ok()?);
    let material = bundle.material_named("cf_m_body_create")?;
    Some((bundle, material))
}
/// As the open's own lookups (`extract.rs`, `body_paint::resolve`): a row that names nothing, or whose picture does not
/// read, draws nothing there either.
fn what(root: &Path, t: &Target, entry: Option<&ListEntry>, from: &From) -> Result<What, String> {
    let picture = |column: &str| entry.filter(|e| { let n = e.info(column); !n.is_empty() && n != "0" })
        .and_then(|e| { let asset = crate::catalog_textures::display_asset(&e.info(column));
            Some((crate::catalog_textures::display_texture(root, e, column)?.0, crate::clothes_texture::own_texture_sampling(root, e, &e.main_ab, &[&asset]).map(|s| [s.filter, s.wrap_u, s.wrap_v, i32::from(s.srgb), s.mip_count]))) })
        .map(|(png, settings)| settings.map(|settings| Arc::new(Over { png, settings })).ok_or("the kind's texture has no sampling of its own")).transpose();
    let any = entry.is_some_and(|e| e.id != 0);
    Ok(match t.category {
        3 => {
            let (entry, i) = (entry.ok_or("a preset has to be chosen")?, layer(&t.key).ok_or("no such layer")?);
            let missing = "the preset has no usable range";
            What::Place(i, crate::body_paint::limits(entry).ok_or(missing)?, crate::body_paint::default_rates(entry).ok_or(missing)?)
        }
        420 => What::Detail(entry.filter(|_| any).and_then(|e| crate::catalog_textures::row_png(root, e, "NormallMapDetail")).map(|png| {
            let values = crate::clothes_texture::convert_runtime_normal_map(png);
            let encoded = from.encoded.then(|| crate::clothes_texture::body_detail_normal_for_srgb_slot(values.clone()));
            Arc::new(Detail { values, encoded })
        })),
        421 => {
            let i = layer(&t.key).ok_or("no such layer")?;
            What::Paint(i, match entry.filter(|_| any) {
                Some(e) => { let (_, material) = create_material(root).ok_or("the body's create material does not read")?; crate::body_paint::texture(root, e, &material, i, false).map(Arc::new) }
                None => None,
            })
        }
        423 => What::Nipple(picture("NipTex")?),
        424 => What::UnderHair(any, if any { picture("UnderhairTex")? } else { None }),
        _ => What::Nothing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::OkSession;

    fn open(card: &Path) -> OkSession {
        let c = |p: &Path| std::ffi::CString::new(p.to_string_lossy().as_ref()).unwrap();
        let (mut out, mut err) = (std::ptr::null_mut(), vec![0i8; 2048]);
        let state = unsafe { crate::ffi::session_open(c(&crate::test_support::game_path("")).as_ptr(), c(card).as_ptr(), 0, &mut out, err.as_mut_ptr(), err.len() as i32) };
        assert!(state == 0 && !out.is_null(), "{}: {}", card.display(), unsafe { std::ffi::CStr::from_ptr(err.as_ptr()) }.to_string_lossy());
        *unsafe { Box::from_raw(out) }
    }
    /// The card with `picks` written as `apply` writes them.
    fn written(root: &Path, cache: &Path, card: &[u8], picks: &[(&str, String)]) -> Vec<u8> {
        let items = catalog(root, cache).unwrap();
        let mut blocks = blocks_from_card(card).unwrap();
        if let Some(b) = original_metadata(root, cache, card).unwrap() { blocks.insert("KKEx".into(), b); }
        let mut raw = write_blocks(card, blocks).unwrap();
        for (target, key) in picks {
            let t = targets().into_iter().find(|t| t.key == *target).unwrap();
            let item = (!key.is_empty()).then(|| items.iter().find(|i| i.key == *key && i.entry.category_no == t.category).unwrap());
            raw = apply_item(&raw, &t, item, 0, None, &items).unwrap();
        }
        raw
    }
    /// The names Sideloader stores a body's mods under. Reverse: leave the presets as "ChaFileBody.paintLayoutId.0".
    #[test]
    fn the_body_kinds_are_stored_under_sideloaders_names() {
        let named: Vec<String> = PICKED.iter().map(|p| targets().into_iter().find(|t| t.key == *p).unwrap().property).collect();
        assert_eq!(named, ["detailId", "sunburnId", "nipId", "underhairId", "PaintID1", "PaintID2", "PaintLayoutID1", "PaintLayoutID2"].map(|n| format!("ChaFileBody.{n}")));
    }
    /// An overlay put on or taken off by the skin overlay page, and both paints under it, is the card opened again.
    #[test]
    #[ignore = "opens local character cards (OK_LIVE_CARDS, OK_TEST_GAME_ROOT)"]
    fn a_skin_overlay_changed_live_is_the_card_opened_again() {
        let list = std::env::var("OK_LIVE_CARDS").expect("OK_LIVE_CARDS=<list file>");
        if std::env::var("OK_BASE_LIBRARY").is_err() { std::env::set_var("OK_BASE_LIBRARY", crate::repo_root().join("Content/IndependentResources/base_v1").to_string_lossy().into_owned()); }
        std::env::set_var("OK_NO_VIEW_MEMO", "1"); std::env::set_var("OK_NOCACHE", "1");
        crate::live_body::set_keep(true); crate::live_face::set_keep(true);
        let (root, cache) = (crate::test_support::game_path(""), crate::repo_root().join("Saved/AppearanceEditor/cache"));
        let scratch = std::env::temp_dir().join(format!("ok-live-overlay-{}.png", std::process::id()));
        let picture = scratch.with_extension("layer.png");
        image::RgbaImage::from_fn(512, 512, |x, y| image::Rgba([(x / 2) as u8, (y / 2) as u8, 90, if (x / 32 + y / 32) % 2 == 0 { 180 } else { 0 }])).save(&picture).unwrap();
        let (mut compared, mut wrong) = (0, Vec::new());
        for card in std::fs::read_to_string(&list).unwrap().lines().map(|l| l.trim_start_matches('\u{feff}').trim()).filter(|l| !l.is_empty()) {
            let mut bytes = crate::oklib::strip_ok_chunks(&written(&root, &cache, &std::fs::read(card).unwrap(), &[])).unwrap();
            std::fs::write(&scratch, &bytes).unwrap();
            let shown = open(&scratch);
            let Some(live) = shown.live_body.clone() else { wrong.push(format!("{card}: no live body")); continue };
            for change in [json!({"plugin": "KSOX", "type": 1, "png": picture}), json!({"plugin": "KSOX", "type": 3, "png": picture}), json!({"plugin": "KSOX", "type": 4, "png": picture}), json!({"plugin": "KSOX", "type": 2, "png": picture}),
                json!({"plugin": "KSOX", "type": 1, "clear": true}), json!({"plugin": "KSOX", "type": 3, "clear": true}), json!({"plugin": "KSOX", "type": 4, "clear": true}), json!({"plugin": "KSOX", "type": 2, "clear": true})] {
                bytes = overlays::apply(&bytes, 0, &[change.clone()]).unwrap();
                std::fs::write(&scratch, &bytes).unwrap();
                let kind = read(&root, &cache, "overlays:0", &scratch.to_string_lossy(), &live.from, &live.overlays(), true).unwrap();
                let of_face = matches!(change["type"].as_i64(), Some(2 | 4));
                let face = shown.live_face.clone().expect("no live face");
                let drawn = face.pick(&super::super::live_kind::read(&root, &cache, "overlays:0", &scratch.to_string_lossy(), &face.from).unwrap());
                // Under Material Editor's picture neither is seen, here or opened again.
                let (face_under, body_under) = (face.draw().is_err(), live.parts_covered());
                if drawn != Some(i32::from(of_face && !face_under)) { wrong.push(format!("{card} {change}: the face answered {drawn:?}")); }
                if live.pick(&kind) != Some(i32::from(!of_face && !body_under)) { wrong.push(format!("{card} {change}: not drawn again")); }
                let again = open(&scratch);
                let looks = again.parts.iter().find(|p| p.role == "head" && p.name.eq_ignore_ascii_case("cf_o_face")).unwrap();
                if !face_under && crate::teximg::load_from_memory(looks.png.as_deref().unwrap()).unwrap().into_rgba8() != face.draw().unwrap() { wrong.push(format!("{card} {change}: another face")); }
                let want = again.parts.iter().find(|p| p.role == "body").unwrap();
                let got = live.draw(0).unwrap();
                compared += 1;
                if !body_under && crate::teximg::load_from_memory(want.png.as_deref().unwrap()).unwrap().into_rgba8() != got { wrong.push(format!("{card} {change}: another texture")); }
            }
        }
        for f in [&scratch, &picture] { let _ = std::fs::remove_file(f); }
        println!("LIVEOVERLAY compared={compared} wrong={wrong:?}");
        assert!(compared > 0 && wrong.is_empty());
    }
    const PICKED: [&str; 8] = ["body_detail", "sunburn", "nipple", "underhair", "bodypaint0", "bodypaint1", "bodypaint_layout0", "bodypaint_layout1"];

    /// **A kind picked live is the card opened again with it**: for every card of `OK_LIVE_CARDS`, `OK_LIVE_ROUNDS` rounds
    /// (default 4) of one row of every list of the body page -- none, the game's and mods' in turn -- are put on the shown
    /// body and written to the card; opened, every texture of the skin and every value must be the same.
    /// Reverse: `OK_LIVE_REVERSE=1` leaves the last round's picks on -- it must fail.
    #[test]
    #[ignore = "opens local character cards (OK_LIVE_CARDS, OK_TEST_GAME_ROOT)"]
    fn a_kind_picked_live_is_the_card_opened_again() {
        let list = std::env::var("OK_LIVE_CARDS").expect("OK_LIVE_CARDS=<list file>");
        if std::env::var("OK_BASE_LIBRARY").is_err() { std::env::set_var("OK_BASE_LIBRARY", crate::repo_root().join("Content/IndependentResources/base_v1").to_string_lossy().into_owned()); }
        std::env::set_var("OK_NO_VIEW_MEMO", "1"); std::env::set_var("OK_NOCACHE", "1");
        crate::live_body::set_keep(true);
        let (root, cache) = (crate::test_support::game_path(""), crate::repo_root().join("Saved/AppearanceEditor/cache"));
        let rounds = std::env::var("OK_LIVE_ROUNDS").ok().and_then(|n| n.parse::<usize>().ok()).unwrap_or(4);
        let reverse = std::env::var_os("OK_LIVE_REVERSE").is_some();
        let items = catalog(&root, &cache).unwrap();
        let rows = |category: i32, modded: bool| items.iter().filter(|i| i.entry.category_no == category && if modded { !i.source.is_empty() && !i.guid.is_empty() } else { i.source.is_empty() })
            .map(|i| i.key.clone()).collect::<Vec<_>>();
        let scratch = std::env::temp_dir().join(format!("ok-live-body-kind-{}.png", std::process::id()));
        let (mut opened, mut compared, mut drawn, mut wrong, mut slowest) = (0, 0, BTreeMap::<&str, usize>::new(), Vec::<String>::new(), 0f64);
        for (n, card) in std::fs::read_to_string(&list).unwrap().lines().map(|l| l.trim_start_matches('\u{feff}').trim()).filter(|l| !l.is_empty()).enumerate() {
            let bytes = std::fs::read(card).unwrap();
            // Both paints are given some opacity: most cards have it at none.
            let bytes = properties::patch_paths(&bytes, 0, &[("body.paintColor.0.3".into(), json!(0.8)), ("body.paintColor.1.3".into(), json!(0.6))]).unwrap();
            let bytes = crate::oklib::strip_ok_chunks(&bytes).unwrap();
            std::fs::write(&scratch, &bytes).unwrap();
            let mut shown = open(&scratch);
            let Some(live) = shown.live_body.clone() else { wrong.push(format!("{card}: no live body")); continue };
            for round in 0..rounds {
                let mut picks = Vec::new();
                // OK_LIVE_ONLY=<targets>: these alone, to find which one is wrong.
                let only = std::env::var("OK_LIVE_ONLY").ok();
                for (at, target) in PICKED.into_iter().enumerate().filter(|(_, t)| only.as_ref().is_none_or(|o| o.split(',').any(|o| o == *t))) {
                    let t = targets().into_iter().find(|t| t.key == target).unwrap();
                    let from = rows(t.category, (round + at) % 2 == 1);
                    let from = if from.is_empty() { rows(t.category, false) } else { from };
                    // Every fourth: none (a preset has no none).
                    let key = if (round + at + n) % 4 == 3 && t.category != 3 { String::new() } else { from[(round * 7 + at * 3 + n * 11) % from.len()].clone() };
                    let began = std::time::Instant::now();
                    let kind = match read(&root, &cache, target, &key, &live.from, &live.overlays(), true) { Ok(kind) => kind, Err(e) => { wrong.push(format!("{card} {target} {key}: {e}")); continue } };
                    slowest = slowest.max(began.elapsed().as_secs_f64() * 1000.);
                    assert!(read(&root, &cache, target, &key, &live.from, &live.overlays(), false).is_ok(), "{target} {key} was not kept");
                    *drawn.entry(target).or_default() += usize::from(kind.what.bytes() > 0);
                    if !(reverse && round + 1 == rounds) && live.pick(&kind).is_none() { wrong.push(format!("{card} {target} {key}: not taken")); continue; }
                    picks.push((target, key));
                }
                // A preset's four numbers are written as well, as the reader does (the card's own preset picked again writes nothing).
                let places: Vec<_> = picks.iter().filter(|(t, _)| t.contains("layout")).flat_map(|(t, _)| { let i = layer(t).unwrap(); (0..4).map(move |axis| format!("body.paintLayout.{i}.{axis}")) })
                    .map(|key| { let v = live.value(&key).unwrap(); (key, json!(v)) }).collect();
                let card_now = properties::patch_paths(&written(&root, &cache, &bytes, &picks), 0, &places).unwrap();
                std::fs::write(&scratch, crate::oklib::strip_ok_chunks(&card_now).unwrap()).unwrap();
                if std::env::var_os("OK_LIVE_ROWS").is_some() {
                    let c = crate::card::parse_card_bytes(&card_now, 0).unwrap();
                    for r in c.resolves.iter().filter(|r| r.category_no == 3) { println!("PAINTS row {r:?}"); }
                    println!("PAINTS ids {:?} picks {:?}", c.body_paint_layout_ids, picks.iter().filter(|p| p.0.contains("layout")).map(|p| items.iter().find(|i| i.key == p.1).map(|i| (&i.guid, i.entry.id, &i.entry.name, &i.source, i.entry.info("CenterY"), i.entry.info("MoveY")))).collect::<Vec<_>>());
                }
                let again = open(&scratch);
                opened += 1;
                assert_eq!(shown.parts.len(), again.parts.len(), "{card}");
                for recipe in 0.. {
                    let Ok(image) = live.draw(recipe) else { break };
                    live.store_texture(&mut shown, recipe, &crate::encode_png(&image).unwrap());
                }
                live.store(&mut shown);
                for (a, b) in shown.parts.iter().zip(&again.parts).filter(|(a, _)| a.role == "body" || a.draws_body) {
                    let values = |p: &crate::session::SessionPart| (p.overcolor, p.overcolor2, p.nip_size, p.normal_detail_scale,
                        p.source_material.as_ref().map(|m| m.colors.iter().map(|(k, v)| (k.clone(), v.map(f32::to_bits))).collect::<BTreeMap<_, _>>()));
                    let sampling = |p: &crate::session::SessionPart| p.runtime_textures.iter().map(|(k, v)| (k.clone(), *v)).collect::<BTreeMap<_, _>>();
                    let same = [a.png == b.png && a.detail_mask == b.detail_mask, a.overtex_png == b.overtex_png, a.overtex2_png == b.overtex2_png, a.normal_detail == b.normal_detail, values(a) == values(b), sampling(a) == sampling(b)];
                    compared += same.len();
                    if !same[0] {
                        let read = |p: &crate::session::SessionPart| crate::teximg::load_from_memory(p.png.as_deref().unwrap()).unwrap().into_rgba8();
                        let (x, y) = (read(a), read(b));
                        println!("PAINTS live {} opened {}", live.paints_said(), again.live_body.as_ref().map(|l| l.paints_said()).unwrap_or_default());
                        println!("TEXTURE {}: {:?} {:?} max_error={} pixels={}", a.name, x.dimensions(), y.dimensions(), x.as_raw().iter().zip(y.as_raw()).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0), x.pixels().zip(y.pixels()).filter(|(a, b)| a != b).count());
                    }
                    if !same[5] { println!("SAMPLING {}: live {:?} opened {:?}", a.name, sampling(a), sampling(b)); }
                    if same.contains(&false) { wrong.push(format!("{card} round {round} {}: texture, nipple, under-hair, detail, values, sampling = {same:?}; {picks:?}", a.name)); }
                }
            }
        }
        let _ = std::fs::remove_file(&scratch);
        println!("LIVEBODYKIND opened={opened} compared={compared} with a picture={drawn:?} slowest read {slowest:.0} ms wrong={}\n{}", wrong.len(), wrong.join("\n"));
        assert!(compared > 0 && ["body_detail", "nipple", "underhair", "bodypaint0", "bodypaint1"].iter().all(|t| drawn.get(t).is_some_and(|n| *n > 0)), "nothing was compared");
        assert!(wrong.is_empty(), "a kind picked live is not the card opened again");
    }
}
