//! **Another kind of makeup, shown without opening the card again** (the user, 2026-12-22: eyeshadow, cheek, lip, face
//! paint and their position presets must answer the click). What the picked list row draws is read here, by the same
//! functions an open reads it with; `live_face.rs` puts it on the face. The card is written behind it with `apply`'s own
//! patch (`properties_apply`'s `picks`), so what is saved is what a pick always saved.
use super::*;
use crate::{list::ListEntry, live_face::{From, Kind, Over, Thin, What}};
use std::sync::{Arc, Mutex};

/// Read kinds, newest last: textures of the installation, whoever wears them. Never anything of a card.
static READ: Mutex<Vec<(String, Arc<Kind>)>> = Mutex::new(Vec::new());

fn named(root: &Path, target: &str, key: &str, from: &From) -> String { format!("{}|{target}|{key}|{from:?}", root.display()) }
/// Where a card opened from the game folder `opened` finds what the list of `root` calls `key`: the root to read and the key
/// there. A mod's row is the same row of the same mod in that folder -- its own copy of it, as an open there takes it; what
/// both games have, and no item, is read as listed. Err: that folder has no such row (what she would wear then, only an open
/// shows), or, without `wait`, it is not known yet.
pub(crate) fn where_opened(root: &Path, opened: Option<&str>, cache: &Path, target: &str, key: &str, wait: bool) -> Result<(PathBuf, String), String> {
    let as_listed = || Ok((root.to_owned(), key.to_owned()));
    let Some(opened) = opened.filter(|o| !o.is_empty()).map(Path::new).filter(|_| !key.is_empty() && key != "=" && !target.starts_with("overlays:")) else { return as_listed() };
    if opened.canonicalize().ok() == root.canonicalize().ok() { return as_listed(); }
    static KNOWN: Mutex<BTreeMap<(PathBuf, PathBuf, String), Result<Option<String>, String>>> = Mutex::new(BTreeMap::new());
    let place = (root.to_owned(), opened.to_owned(), key.to_owned());
    let known = KNOWN.lock().unwrap_or_else(|e| e.into_inner()).get(&place).cloned();
    let known = match known {
        Some(known) => known,
        None if !wait => return Err("not read yet".into()),
        None => {
            let listed = catalog(root, cache)?;
            let item = listed.iter().find(|i| i.key == key).ok_or("no such item")?;
            let there = if item.source.is_empty() { Ok(None) } else if crate::modsindex::guid_archive(&opened.join("mods"), &item.guid).is_none() {
                // Its copy lies there and no index says so: an open there goes without it (it never walks the mods).
                Err(format!("an open of her card's folder finds no mod {}", item.guid))
            } else {
                catalog(opened, cache)?.iter().find(|i| i.entry.category_no == item.entry.category_no && i.entry.id == item.entry.id && !i.guid.is_empty() && i.guid.eq_ignore_ascii_case(&item.guid))
                    .map(|i| Some(i.key.clone())).ok_or(format!("the folder her card is opened from has no {} {}", item.guid, item.entry.id))
            };
            // Not a refusal: that folder's index can still be on its way.
            if there.is_ok() { KNOWN.lock().unwrap_or_else(|e| e.into_inner()).insert(place, there.clone()); }
            there
        }
    };
    match known? { Some(key) => Ok((opened.to_owned(), key)), None => as_listed() }
}
/// The kind if this process has read it already: a click on it draws the same frame.
pub(crate) fn read_already(root: &Path, target: &str, key: &str, from: &From) -> Option<Arc<Kind>> {
    let name = named(root, target, key, from);
    let mut all = READ.lock().unwrap_or_else(|e| e.into_inner());
    let at = all.iter().position(|(n, _)| *n == name)?;
    let hit = all.remove(at);
    all.push(hit);
    all.last().map(|(_, kind)| kind.clone())
}
/// Err: not a pick this can show -- the caller opens
/// the card again, as it always did.
pub(crate) fn read(root: &Path, cache: &Path, target: &str, key: &str, from: &From) -> Result<Arc<Kind>, String> {
    if let Some(kind) = read_already(root, target, key, from) { return Ok(kind); }
    // The card the skin overlay page wrote; its body's half is live_body_kind.rs.
    if let Some(outfit) = target.strip_prefix("overlays:") {
        let outfit = outfit.parse().map_err(|_| "no such outfit")?;
        let card = crate::card::parse_card_bytes(&crate::gamefs::read(key).map_err(|e| e.to_string())?, outfit).map_err(|e| e.to_string())?;
        return Ok(Arc::new(Kind { target: target.into(), what: What::Overlays([4, 2].map(|kind| crate::clothes_texture::ksox_overlay_png(&card, outfit, kind)),
            [[7, 8], [9, 10]].map(|eye| eye.map(|kind| crate::clothes_texture::ksox_overlay_png(&card, outfit, kind).map(Arc::new))),
            [20, 30].map(|kind| crate::clothes_texture::ksox_overlay_png(&card, outfit, kind).map(Arc::new))) }));
    }
    let t = targets().into_iter().find(|t| t.key == target).ok_or("unknown appearance target")?;
    if !matches!(t.category, 7 | 8 | 400..=415) || t.section != "face" { return Err(format!("{target} is not a kind the face can show live")); }
    let began = std::time::Instant::now();
    // Reading for no open: an original card's open beside this one must not decide what the library answers.
    let _no_open = crate::oklib::library_reads_of_no_open();
    let waited = began.elapsed();
    let items = catalog(root, cache)?;
    let listed = began.elapsed();
    // No item: the card stores 0, and the original looks row 0 up like any other.
    let item = items.iter().find(|i| i.entry.category_no == t.category && if key.is_empty() { i.source.is_empty() && i.entry.id == 0 } else { i.key == key });
    if item.is_none() && !key.is_empty() { return Err("no such item".into()); }
    if item.is_some_and(|i| !i.source.is_empty() && i.guid.is_empty()) { return Err("the mod has no identity".into()); }
    let entry = item.map(|i| {
        let mut entry = i.entry.clone();
        if !i.source.is_empty() { entry.extra.entry("__zip".into()).or_insert_with(|| i.source.clone()); }
        entry
    });
    // A Koikatsu 1 card is drawn from its own game's rows and textures (both games name them alike; the pixels differ).
    let what = match &from.kk {
        Some(own) if t.block != "Preset" => {
            crate::oklib::ensure_library(own)?;
            let entry = match entry { Some(e) if e.extra.contains_key("__zip") => Some(e), Some(e) => own_row(own, t.category, e.id), None => None };
            what(own, &t, entry.as_ref(), from.head)?
        }
        _ => what(root, &t, entry.as_ref(), from.head)?,
    };
    if began.elapsed().as_millis() > 100 {
        crate::ffi::ffi_log(0, &format!("ok-extract: live kind {target}: waited for an open {} ms, list {} ms, texture {} ms", waited.as_millis(), (listed - waited).as_millis(), (began.elapsed() - listed).as_millis()));
    }
    let kind = Arc::new(Kind { target: target.into(), what });
    let mut all = READ.lock().unwrap_or_else(|e| e.into_inner());
    all.push((named(root, target, key, from), kind.clone()));
    while all.len() > 1 && all.iter().map(|(_, k)| k.bytes()).sum::<usize>() > crate::live_face::KIND_BUDGET.load(std::sync::atomic::Ordering::Relaxed) { all.remove(0); }
    Ok(kind)
}
pub(super) fn own_row(own: &Path, category: i32, id: i32) -> Option<ListEntry> {
    static ROWS: Mutex<Option<(PathBuf, crate::list::ChaListCatalog)>> = Mutex::new(None);
    let mut rows = ROWS.lock().unwrap_or_else(|e| e.into_inner());
    if rows.as_ref().is_none_or(|(of, _)| of != own) { *rows = Some((own.to_owned(), crate::list::load_characustom_dir(&own.join("abdata/list/characustom")))); }
    rows.as_ref()?.1.get(category, id).cloned()
}
fn what(root: &Path, t: &Target, entry: Option<&ListEntry>, head: i32) -> Result<What, String> {
    let named = |entry: &ListEntry, column: &str| { let n = entry.info(column); !n.is_empty() && n != "0" && !entry.main_ab.is_empty() && entry.main_ab != "0" };
    Ok(match t.category {
        7 | 8 => {
            let entry = entry.ok_or("a preset has to be chosen")?;
            let number = |column: &str| entry.info(column).trim().parse::<f64>().ok().map(|v| v as f32).filter(|v| v.is_finite()).ok_or_else(|| format!("the preset has no {column}"));
            What::Place([number("PosX")?, number("PosY")?, if t.category == 8 { 0. } else { number("Rot")? }, number("Scale")?])
        }
        // As `extract.rs` puts it on the face's draw material.
        400 => {
            let read = |column: &str| entry.filter(|e| e.id != 0 && named(e, column)).and_then(|e| crate::catalog_textures::row_png(root, e, column));
            What::Detail([read("LineMask").map(crate::face_texture::orient_raw_mask), read("NormallMapDetail").map(crate::clothes_texture::convert_runtime_normal_map)].map(|p| p.map(Arc::new)))
        }
        402 | 404 | 405 | 415 => {
            let (at, column) = match t.key.as_str() { "cheek" => (0, "CheekTex"), "lipline" => (1, "LiplineTex"), "facepaint0" => (2, "PaintTex"),
                "facepaint1" => (3, "PaintTex"), "mole" => (4, "MoleTex"), other => return Err(format!("{other} is no layer of the face")) };
            let texture = match entry.filter(|e| named(e, column)) {
                Some(entry) => Some(crate::face_create_source::layer(root, entry, column).ok_or("the kind's texture does not read")?),
                None => None,
            };
            What::Layer(at, Arc::new(texture))
        }
        401 | 403 => {
            let (at, column) = if t.category == 403 { (0, "LipTex") } else { (1, "EyeshadowTex") };
            What::Over(at, match entry.filter(|e| named(e, column)) {
                Some(entry) => {
                    let (png, settings) = crate::catalog_textures::display_texture(root, entry, column).ok_or("the kind's texture does not read")?;
                    Some(Arc::new(Over::new(png, settings.ok_or("the kind's texture has no sampling of its own")?)))
                }
                None => None,
            })
        }
        // As `head_body.rs` reads each of them for an open.
        407 | 408 => {
            let entry = entry.ok_or("no such row")?;
            let names = crate::head_body::detail_names(entry, &[if t.category == 407 { "EyeWhiteTex" } else { "EyeTex" }], false, head);
            let refs: Vec<&str> = names.iter().map(String::as_str).collect();
            if refs.is_empty() { return Err("the row names no texture".into()); }
            let (png, flip, space) = crate::catalog_textures::runtime_row_source_with_color_space(root, entry, &entry.main_ab, &refs)
                .or_else(|| crate::png_from_list_entry(root, entry, &refs, &[], &[]).map(|png| { let space = crate::face_texture::face_base_color_space(root, Some(entry), &names[0], &png); (png, false, space) }))
                .ok_or("the row names no texture that reads")?;
            let linear = space == Some(0);
            if t.category == 407 { What::Thin(vec![Some(Arc::new(Thin::white(png, linear, flip)))]) }
            else { What::Pupil(usize::from(t.key.ends_with('1')), Arc::new(if flip { crate::flip_runtime_blit_v(png) } else { png }), linear) }
        }
        409 => What::Gradient(usize::from(t.key.ends_with('1')), entry.filter(|e| e.id != 0).and_then(|e| crate::catalog_textures::gradient_of(root, e)).map(Arc::new)),
        410 | 411 => {
            let (at, column) = if t.category == 410 { (0, "EyeHiUpTex") } else { (1, "EyeHiDownTex") };
            let name = entry.map(|e| e.info(column)).filter(|n| !n.is_empty() && n != "0");
            let png = match (entry, &name) { (Some(entry), Some(name)) => Some(crate::png_from_list_entry(root, entry, &[name], &[], &[]).as_deref().and_then(crate::flip_png_v)
                .ok_or("the kind's texture does not read")?), _ => None };
            What::Highlight(at, png.map(|png| Arc::new(Over { png, settings: [1, 1, 1, 1, 0], said: None })))
        }
        414 => {
            let entry = entry.ok_or("no such row")?;
            let names = crate::head_body::detail_names(entry, &["NoseTex"], false, head);
            let refs: Vec<&str> = names.iter().map(String::as_str).collect();
            // The list's explicit "none" draws nothing.
            let png = if refs.is_empty() || entry.main_ab.is_empty() || entry.main_ab == "0" { crate::unity::solid_png([0.; 4], 8, 8) }
                else { crate::png_from_list_entry(root, entry, &refs, &[], &[]).map(|png| crate::flip_png_v(&png).unwrap_or(png)) };
            What::Thin(vec![Some(Arc::new(Thin::picture(png.ok_or("the row names no texture that reads")?)))])
        }
        _ => {
            let entry = entry.ok_or("no such row")?;
            let columns: &[&str] = match t.category { 406 => &["EyebrowTex"], 413 => &["EyelineDownTex"], _ => &["EyelineUpTex", "EyelineShadowTex"] };
            let mut pictures = Vec::new();
            for column in columns {
                let names = crate::head_body::detail_names(entry, &[column], t.category != 406, head);
                let refs: Vec<&str> = names.iter().map(String::as_str).collect();
                let png = if refs.is_empty() || entry.main_ab.is_empty() || entry.main_ab == "0" { None } else { crate::catalog_textures::direct_catalog_png(root, entry, &refs) };
                pictures.push(png);
            }
            if std::env::var_os("OK_LIVE_FACE_PROFILE").is_some() { println!("KIND {} {:?} {} {:?} main={} zip={:?}", t.key, entry.id, entry.main_ab, columns.iter().map(|c| entry.info(c)).collect::<Vec<_>>(), entry.main_tex, entry.extra.get("__zip")); }
            // A row that draws nothing leaves the part as its prefab has it: what that is, only an open knows.
            if pictures[0].is_none() { return Err("the row names no texture that reads".into()); }
            What::Thin(pictures.into_iter().map(|p| p.map(|png| Arc::new(Thin::picture(png)))).collect())
        }
    })
}
