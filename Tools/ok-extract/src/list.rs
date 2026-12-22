#[allow(unused_imports)] use crate::gamefs::GamePath as _;
use std::collections::HashMap;
use std::io::Cursor;
use std::path::Path;

use rmpv::Value;
use unity_asset_binary::asset::parse_serialized_file;
use unity_asset_decode::object::UnityObject;
use unity_asset_core::UnityValue;

const TEXT_ASSET: i32 = 49;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct ListEntry {
    pub category_no: i32,
    pub id: i32,
    pub name: String,
    pub main_ab: String,
    pub main_data: String,
    pub main_tex: String,
    pub parent: String,
    #[serde(serialize_with="crate::ordered::map")]
    pub extra: HashMap<String, String>,
}

impl ListEntry {
    pub fn info(&self, key: &str) -> String {
        if key.eq_ignore_ascii_case("MainTex") && !self.main_tex.is_empty() {
            return self.main_tex.clone();
        }
        if key.eq_ignore_ascii_case("MainAB") && !self.main_ab.is_empty() {
            return self.main_ab.clone();
        }
        if key.eq_ignore_ascii_case("MainData") && !self.main_data.is_empty() {
            return self.main_data.clone();
        }
        if key.eq_ignore_ascii_case("Parent") && !self.parent.is_empty() {
            return self.parent.clone();
        }
        self.extra
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    }
}

/// A `ChaListDefine.CategoryNo`'s own name, which is the prefix every vanilla item of that category has in its
/// `MainAB` path (`chara/co_top_00.unity3d`). Taken from the game's enum (kk_decomp `ChaListDefine.cs:5`); the
/// coordinate and hairstyle categories, which are the ones a card's sideloader resolve names. None for anything
/// else, which makes `id_is_a_vanilla_coincidence` answer false -- the id is kept, as it is today.
pub(crate) fn category_key(category_no: i32) -> Option<&'static str> {
    Some(match category_no {
        100 => "bo_head", 101 => "bo_hair_b", 102 => "bo_hair_f", 103 => "bo_hair_s", 104 => "bo_hair_o",
        105 => "co_top", 106 => "co_bot", 107 => "co_bra", 108 => "co_shorts", 109 => "co_gloves",
        110 => "co_panst", 111 => "co_socks", 112 => "co_shoes",
        120 => "ao_none", 121 => "ao_hair", 122 => "ao_head", 123 => "ao_face", 124 => "ao_neck",
        125 => "ao_body", 126 => "ao_waist", 127 => "ao_leg", 128 => "ao_arm", 129 => "ao_hand", 130 => "ao_kokan",
        200 => "cpo_sailor_a", 201 => "cpo_sailor_b", 202 => "cpo_sailor_c",
        210 => "cpo_jacket_a", 211 => "cpo_jacket_b", 212 => "cpo_jacket_c",
        _ => return None,
    })
}

/// `category_key` backwards: the number a category's name stands for. Sideloader's `<migrationInfo>` writes that
/// attribute either way -- `category="107"` and `category="co_bra"` both occur in this installation -- and a name
/// parsed as a number fails, which used to read as "no category given", i.e. **applies to every category**: a
/// `co_bra` migration then moved a gloves slot that happened to carry the same id and her glove disappeared
/// (2026-12-17, `CrowdAPNG/C014`, `ZMX008:71`). A name this does not know must not become "any" either -- the caller
/// drops the entry instead.
/// The texture categories count too: `mt_eyeline_up` and `mt_eyeline_down` are what two of this installation's
/// archives write there, and dropping them (which the first cut of this did, loudly) would make those migrations
/// inert for no reason.
pub(crate) fn category_no(key: &str) -> Option<i32> {
    let key = key.trim();
    (100..=504).find(|n| category_key_with_textures(*n).is_some_and(|k| k.eq_ignore_ascii_case(key)))
}

/// `category_key` plus the texture categories, for the question "has the original taken this texture id off"
/// (`face_texture::texture_id_taken_off`). Kept apart from `category_key` **on purpose**: that one decides whether a
/// part comes off, and extending it would silently change what `lookup_entry` answers for every face and body texture
/// row as well -- a different question, with its own pictures to shoot first.
pub(crate) fn category_key_with_textures(category_no: i32) -> Option<&'static str> {
    if let Some(key) = category_key(category_no) { return Some(key) }
    Some(match category_no {
        400 => "mt_face_detail", 401 => "mt_eyeshadow", 402 => "mt_cheek", 403 => "mt_lip", 404 => "mt_lipline",
        405 => "mt_face_paint", 406 => "mt_eyebrow", 407 => "mt_eye_white", 408 => "mt_eye", 409 => "mt_eye_gradation",
        410 => "mt_eye_hi_up", 411 => "mt_eye_hi_down", 412 => "mt_eyeline_up", 413 => "mt_eyeline_down",
        414 => "mt_nose", 415 => "mt_mole", 416 => "face_preset",
        420 => "mt_body_detail", 421 => "mt_body_paint", 422 => "mt_sunburn", 423 => "mt_nip", 424 => "mt_underhair",
        430 => "mt_pattern", 431 => "mt_emblem", 432 => "mt_ramp", 433 => "mt_hairgloss",
        500 => "ex_bo_body", 501 => "ex_bo_head", 502 => "ex_bo_hair", 503 => "ex_co_clothes", 504 => "ex_co_shoes",
        _ => return None,
    })
}

/// The card names a mod this installation does not have, and the id it stored happens to exist in the list: is that
/// list row the thing the card asked for, or an unrelated vanilla item that merely shares the id?
///
/// The original decides it by the shape of `MainAB` (field 30), not by anything about the mod
/// (`UniversalAutoResolver.ResolveStructure`, kk_decomp
/// `plugins/KK_BepisPlugins/Sideloader/Sideloader.AutoResolver/UniversalAutoResolver.cs:1016`): strip `chara/`,
/// `.unity3d`, `<CategoryNo>_` and `/`, and
/// * what is left **is a number** -> a plain vanilla item (`chara/co_top_00.unity3d` -> `00`): `ShowGUIDError` and
///   the field is set to **99999999**, i.e. the part is taken off. `ChaControl` then falls back to the slot's
///   default id, which for a clothing slot is 0 (nothing) and for hair is the hairstyle 0 (drawn).
/// * what is left is **not** a number -> "Missing mod detected but matching ID found": the id is kept and that row
///   really is worn.
///
/// We used to always keep it, which is how a card the game shows nude came out wearing the vanilla スパッツ
/// (cat 110 id 2 for `[Frostation] Skin Tight Suit Pack`, B 線 2026-12-04) and how C065's micro skirt came out as
/// the vanilla pleated skirt A (2026-12-02).
pub(crate) fn id_is_a_vanilla_coincidence(entry: &ListEntry, category_no: i32) -> bool {
    id_is_a_vanilla_coincidence_keyed(entry, category_no, category_key(category_no))
}
/// The same rule with the category's key supplied, so the texture categories can ask it
/// (`category_key_with_textures`) without `lookup_entry`'s answer changing with them.
pub(crate) fn id_is_a_vanilla_coincidence_keyed(entry: &ListEntry, _category_no: i32, key: Option<&str>) -> bool {
    let Some(key) = key else { return false };
    let mut rest = entry.main_ab.replace("chara/", "").replace(".unity3d", "");
    rest = rest.replace(&format!("{key}_"), "").replace('/', "");
    !rest.trim().is_empty() && rest.trim().parse::<i64>().is_ok()
}

#[cfg(test)]
mod downgrade_tests {
    use super::*;
    fn entry(category_no: i32, id: i32, main_ab: &str) -> ListEntry {
        ListEntry { category_no, id, name: "x".into(), main_ab: main_ab.into(), main_data: "x".into(),
            main_tex: String::new(), parent: String::new(), extra: Default::default() }
    }

    #[test]
    fn a_vanilla_shaped_main_ab_means_the_part_comes_off_not_that_it_is_worn() {
        // The case B 線 photographed: the stored id 2 of co_panst exists in the list as plain vanilla スパッツ.
        assert!(id_is_a_vanilla_coincidence(&entry(110, 2, "chara/co_panst_00.unity3d"), 110));
        assert!(id_is_a_vanilla_coincidence(&entry(105, 343, "chara/co_top_00.unity3d"), 105));
        assert!(id_is_a_vanilla_coincidence(&entry(101, 0, "chara/bo_hair_b_00.unity3d"), 101));
        // The counter-case, which must still be worn ("Missing mod detected but matching ID found"): a row whose
        // MainAB is not a plain `<category>_<number>` bundle. Getting this wrong strips parts a card really has.
        assert!(!id_is_a_vanilla_coincidence(&entry(105, 70, "chara/sunshine/co_top_70.unity3d"), 105));
        assert!(!id_is_a_vanilla_coincidence(&entry(122, 1, "mod/MyPack/acc.unity3d"), 122));
        assert!(!id_is_a_vanilla_coincidence(&entry(110, 2, ""), 110), "no MainAB at all is not a number");
        // A category the enum does not name keeps the id: no name to strip, so nothing is claimed about it.
        assert!(!id_is_a_vanilla_coincidence(&entry(430, 1, "chara/mt_pattern_00.unity3d"), 430));
        // The strip is per category: the same path under the wrong category is not a number any more, which is
        // exactly why the category name has to come from the game's enum and not from the path itself.
        assert!(!id_is_a_vanilla_coincidence(&entry(110, 2, "chara/co_panst_00.unity3d"), 105));
        assert_eq!(category_key(110), Some("co_panst"));
        assert_eq!(category_key(102), Some("bo_hair_f"));
        assert_eq!(category_key(430), None);
    }
}

#[derive(Debug, Default, Clone)]
pub struct ChaListCatalog {
    /// (category_no, id) -> entry
    pub by_id: HashMap<(i32, i32), ListEntry>,
    /// OK_FIRSTLOAD=A3 layered view: `by_id` holds only what a mounted card pack's archives change, everything
    /// else is read from the catalogue the reader prewarmed (`load_mods_catalog_shared`).
    pub(crate) base: Option<std::sync::Arc<ChaListCatalog>>,
    /// A mods tree's catalogue as an OK card's open sees it (tree_answers.rs): the card's recorded answers first, the
    /// whole tree's catalogue (built on the first question the card has no answer to) for the rest. `by_id` is empty.
    pub(crate) tree: Option<std::sync::Arc<TreeCatalog>>,
    /// The whole mods tree's catalogue, built only if a question `by_id` and `base` cannot answer arrives. An
    /// original card's open asks almost everything about the zipmods the card itself names, and merging the
    /// catalogues of ~7300 archives costs about 1.3 s of every open on this machine, with the sqlite cache or
    /// without it (2026-11-18, the user: reading an original card should not read every mod, only the mods it
    /// uses). Nothing is lost: a question these cannot answer still reaches the whole tree, it just pays then.
    pub(crate) deferred: Option<std::sync::Arc<DeferredMods>>,
}

/// See `ChaListCatalog::deferred`.
#[derive(Debug, Default)]
pub(crate) struct DeferredMods {
    mods_dir: std::path::PathBuf,
    full: std::sync::OnceLock<std::sync::Arc<ChaListCatalog>>,
}
impl Clone for DeferredMods {
    /// A clone shares the folder and, if it was already built, the catalogue.
    fn clone(&self) -> Self {
        let full = std::sync::OnceLock::new();
        if let Some(built) = self.full.get() { let _ = full.set(built.clone()); }
        DeferredMods { mods_dir: self.mods_dir.clone(), full }
    }
}
impl DeferredMods {
    fn full(&self, reason: impl FnOnce() -> String) -> &ChaListCatalog {
        self.full.get_or_init(|| {
            if std::env::var_os("OK_DIAG").is_some() {
                eprintln!("ok-extract: deferred mods catalogue built for {}", reason());
            }
            load_mods_catalog_shared(&self.mods_dir)
        })
    }
}

/// The catalogue of the zipmods a card names, with the whole tree behind it, built only on a miss
/// (`ChaListCatalog::deferred`).
pub fn card_mods_catalog(mods_dir: &Path, zips: &[std::path::PathBuf]) -> std::sync::Arc<ChaListCatalog> {
    let mut cat = ChaListCatalog {
        deferred: Some(std::sync::Arc::new(DeferredMods { mods_dir: mods_dir.to_path_buf(), full: Default::default() })),
        ..Default::default()
    };
    for zip in zips {
        for (key, entry) in zipmod_catalog(zip).by_id.iter() { cat.by_id.entry(*key).or_insert_with(|| entry.clone()); }
    }
    std::sync::Arc::new(cat)
}

/// The lists of these archives and nothing behind them: `card_mods_catalog` for a reader that is no open and has no
/// narrow view to fall back on (`clothing_rules::native`).
pub(crate) fn named_mods_catalog(zips: &[std::path::PathBuf]) -> ChaListCatalog {
    let mut cat = ChaListCatalog::default();
    for zip in zips {
        for (key, entry) in zipmod_catalog(zip).by_id.iter() { cat.by_id.entry(*key).or_insert_with(|| entry.clone()); }
    }
    cat
}

/// See `ChaListCatalog::tree`. While answers are recorded (`record`), every question is answered by `full` and logged.
#[derive(Debug)]
pub(crate) struct TreeCatalog {
    mods_dir: std::path::PathBuf,
    get: HashMap<(i32, i32), Option<ListEntry>>,
    slot: HashMap<(i32, i32, i32), Option<ListEntry>>,
    record: bool,
    /// An OK card's strict open (okstrict.rs): a question without an answer is a gap, never asked of the tree.
    strict: bool,
    full: std::sync::OnceLock<std::sync::Arc<ChaListCatalog>>,
}

impl TreeCatalog {
    fn full(&self) -> &ChaListCatalog {
        self.full.get_or_init(|| {
            if self.strict { return Default::default(); }
            let _spot = crate::profile::spot("tree answer miss: catalogue");
            crate::okstrict::scanning(|| load_mods_catalog_tree(&self.mods_dir))
        })
    }
    /// Logs an answer; an entry from an archive outside the recorded mods folder is not logged (asked of the tree).
    fn log<K: serde::Serialize>(&self, kind: &str, key: &K, found: Option<&ListEntry>) {
        if !self.record { return; }
        let found = match found.cloned() {
            Some(mut e) => {
                if let Some(zip) = e.extra.get("__zip") {
                    // The archive is not under the mods folder this recording is about (an extra folder such as
                    // `_BrokenMods`, a zipmod beside the card, another root), so there is no relative name to write
                    // down -- and nothing at all is recorded for this question. The card is written anyway and its
                    // own strict open then asks it and finds no answer: `okLt cat <cat> <id>`, which is how
                    // CrowdAPNG C042/C049/C063 and demo_C050 fail on `cat 105 343` to this day. Say it while the
                    // card is being made, where the archive is still known (2026-11-30, Docs/ERROR_LOG.md).
                    let Some(relative) = crate::tree_answers::relative(Path::new(zip)) else {
                        crate::profile::line(format!(
                            "OKCARD unrecorded answer: {kind} {} comes from {zip}, outside this recording's mods                              folder -- the card will have no answer for it and its strict open will report a gap",
                            String::from_utf8_lossy(&bincode::serialize(key).unwrap_or_default())
                                .chars().filter(|c| !c.is_control()).collect::<String>()));
                        return;
                    };
                    e.extra.insert("__zip".into(), relative);
                }
                Some(e)
            }
            None => None,
        };
        if let Ok(key) = bincode::serialize(key) { crate::tree_answers::record(kind, &key, &found); }
    }
}

impl ChaListCatalog {
    pub fn get(&self, category_no: i32, id: i32) -> Option<&ListEntry> {
        if let Some(tree) = &self.tree {
            if let Some(answer) = tree.get.get(&(category_no, id)) { return answer.as_ref(); }
            if tree.strict { crate::okstrict::gap(|| format!("okLt cat {category_no} {id}")); return None; }
            let found = tree.full().get(category_no, id);
            tree.log("cat", &(category_no, id), found);
            return found;
        }
        self.by_id.get(&(category_no, id))
            .or_else(|| self.base.as_ref()?.by_id.get(&(category_no, id)))
            .or_else(|| self.deferred.as_ref()?.full(|| format!("cat {category_no} id {id}")).get(category_no, id))
    }

    /// The ids this view already holds for a category **without asking anything**: no strict gap, no
    /// whole-tree build. `None` means "this view cannot say", which a diagnostic must print as such
    /// rather than as an empty list.
    ///
    /// `entries()` below is the wrong tool for a diagnostic denominator: on an OK card's catalogue it is
    /// itself a recorded question (`okLt cat: every entry`), and on a deferred one it builds the whole
    /// mods tree. A miss diagnostic that enumerated it broke **every** OK-card open the moment a second
    /// lookup started reporting its misses -- ten tests, each "the OK card has 1 unanswered question"
    /// (2026-12-04). The denominator is worth having only where it costs nothing.
    pub fn ids_at_hand(&self, category_no: i32) -> Option<Vec<i32>> {
        if self.tree.is_some() || self.deferred.is_some() { return None; }
        let mut v: Vec<i32> = self.by_id.keys().filter(|(c, _)| *c == category_no).map(|(_, id)| *id).collect();
        if let Some(base) = &self.base {
            v.extend(base.by_id.keys().filter(|(c, _)| *c == category_no).map(|(_, id)| *id));
        }
        v.sort_unstable();
        v.dedup();
        Some(v)
    }

    /// One row **without asking anything**, the companion of `ids_at_hand` for a single id: `None` means "this
    /// view cannot say", `Some(None)` "it says there is no such row", `Some(Some(row))` the row.
    ///
    /// A diagnostic must ask this way. `get` on an OK card's recorded catalogue turns every id it was not
    /// recorded with into a new question (`okLt cat <category> <id>`), and the ids a *gap* diagnostic looks up
    /// are exactly the ones no answer was recorded for -- so classifying the gaps of an outfit asked one
    /// unanswerable question per missing part and the card stopped opening (2026-12-18, the same shape as the
    /// 2026-12-04 miss diagnostic in `ids_at_hand`: **a new question about an old card is a broken old card**).
    pub fn row_at_hand(&self, category_no: i32, id: i32) -> Option<Option<&ListEntry>> {
        if let Some(tree) = &self.tree { return tree.get.get(&(category_no, id)).map(|answer| answer.as_ref()); }
        if self.deferred.is_some() { return None; }
        Some(self.by_id.get(&(category_no, id)).or_else(|| self.base.as_ref()?.by_id.get(&(category_no, id))))
    }

    /// Every entry once, the layered view included.
    pub fn entries(&self) -> Box<dyn Iterator<Item = &ListEntry> + '_> {
        if let Some(tree) = &self.tree {
            if tree.strict { crate::okstrict::gap(|| "okLt cat: every entry".into()); }
            return tree.full().entries();
        }
        Box::new(self.by_id.values()
            .chain(self.base.iter().flat_map(|base|
                base.by_id.iter().filter(|(k, _)| !self.by_id.contains_key(k)).map(|(_, e)| e)))
            // Every entry is a question only the whole tree can answer, so it is built here.
            .chain(self.deferred.iter().flat_map(|d| d.full(|| "every entry".into()).entries()
                .filter(|e| !self.by_id.contains_key(&(e.category_no, e.id))))))
    }

    pub fn get_slot(&self, category_no: i32, slot: i32, local_slot: i32) -> Option<&ListEntry> {
        if let Some(tree) = &self.tree {
            if let Some(answer) = tree.slot.get(&(category_no, slot, local_slot)) {
                // **Which branch answered.** A recorded `None` and a catalogue that genuinely lacks the row look
                // identical from outside, and telling them apart by reasoning cost an hour (2026-12-17).
                if crate::profile::var("OK_DIAG").is_ok() {
                    eprintln!("ok-extract: cat-slot recorded answer {category_no} {slot} {local_slot} -> {}",
                        answer.as_ref().map(|e| e.name.as_str()).unwrap_or("<recorded as absent>"));
                }
                return answer.as_ref();
            }
            if tree.strict { crate::okstrict::gap(|| format!("okLt cat-slot {category_no} {slot} {local_slot}")); return None; }
            let found = tree.full().get_slot(category_no, slot, local_slot);
            tree.log("cat-slot", &(category_no, slot, local_slot), found);
            return found;
        }
        self.get(category_no, slot)
            .or_else(|| {
                if local_slot != 0 {
                    self.get(category_no, local_slot)
                } else {
                    None
                }
            })
            .or_else(|| {
                // Deterministic among several candidates (never HashMap order):
                // the slot id before the local id, then the lowest category.
                self.entries().filter(|e| {
                    e.id == slot || (local_slot != 0 && e.id == local_slot)
                }).min_by_key(|e| (e.id != slot, e.category_no, e.id))
            })
    }

    pub fn insert_all(&mut self, entries: Vec<ListEntry>) {
        for e in entries {
            self.by_id.entry((e.category_no, e.id)).or_insert(e);
        }
    }
}

/// The archive's lists once per view (crate::pack_memo): a card's opens look up the same zipmods again and again.
pub(crate) fn zipmod_catalog(path: &Path) -> std::sync::Arc<ChaListCatalog> {
    crate::pack_memo(format!("catalog_from_zipmod|{}", path.display()), || std::sync::Arc::new(catalog_from_zipmod(path)))
}

/// `OK_DEBUG_CATALOG=<cat>:<id>[,<cat>:<id>...]`: says which catalogue built this open's view and whether those
/// items are in it, with the archive each came from. A card's part vanishes when the item it wears is not in the
/// catalogue the open built, and which of the several catalogue paths ran (recorded snapshot, layered, library view,
/// whole tree) decides that (Docs/MOD_CATALOG_SUPPORT_20261126.md §4).
/// `<cat>:*` instead of an id asks for the whole category's **`Sex` column census**: how many rows carry
/// each value, and every row that carries 2 or 3. That is the denominator for KK's one sex filter --
/// `ChaControl.cs:8676-8695` (KK, main `Assembly-CSharp` copy) refuses a 105/107 row and falls back to
/// `defaultId`, then to id 0, when `sex == 0 && Sex == 3` or `sex == 1 && Sex == 2`; **only those two
/// values filter anything**, so a count of "rows with a Sex column" would answer a different question.
/// We read this column for the appearance pages (`appearance::model_flags`) and do **not** apply that
/// fallback anywhere, so the census says how much the missing filter could reach.
pub(crate) fn debug_catalog(which: &str, cat: &ChaListCatalog) {
    static WANT: std::sync::OnceLock<Vec<(i32, i32)>> = std::sync::OnceLock::new();
    static CENSUS: std::sync::OnceLock<Vec<i32>> = std::sync::OnceLock::new();
    let want = WANT.get_or_init(|| std::env::var("OK_DEBUG_CATALOG").ok().iter().flat_map(|v| v.split(',').filter_map(|p| {
        let (c, i) = p.split_once(':')?;
        Some((c.trim().parse().ok()?, i.trim().parse().ok()?))
    }).collect::<Vec<_>>()).collect());
    let census = CENSUS.get_or_init(|| std::env::var("OK_DEBUG_CATALOG").ok().iter().flat_map(|v| v.split(',').filter_map(|p| {
        let (c, i) = p.split_once(':')?;
        (i.trim() == "*").then(|| c.trim().parse().ok())?
    }).collect::<Vec<_>>()).collect());
    if want.is_empty() && census.is_empty() { return; }
    for want_cat in census {
        let rows = || cat.by_id.iter().chain(cat.base.as_ref().into_iter().flat_map(|b| b.by_id.iter()))
            .filter(|((c, _), _)| c == want_cat);
        let mut by_sex: std::collections::BTreeMap<String, usize> = Default::default();
        let mut filtered: Vec<String> = Vec::new();
        for (_, e) in rows() {
            let sex = e.info("Sex");
            let sex = if sex.trim().is_empty() { "(no column)".to_owned() } else { sex.trim().to_owned() };
            *by_sex.entry(sex.clone()).or_default() += 1;
            // Only 2 and 3 are refused, and each refuses one sex: say which, or the row reads as
            // "this item is filtered" when it is filtered for exactly one of the two.
            if sex == "2" || sex == "3" {
                filtered.push(format!("id={} sex={sex} refuses={} name={} zip={}", e.id,
                    if sex == "3" { "male" } else { "female" }, e.name,
                    e.extra.get("__zip").map(String::as_str).unwrap_or("-")));
            }
        }
        // Both halves on one line: the total is what makes the "2 or 3" count mean anything.
        eprintln!("ok-extract: CATALOG {which} cat={want_cat} census rows={} by_sex={by_sex:?} filtered={}",
            rows().count(), filtered.len());
        for row in filtered { eprintln!("ok-extract: CATALOG {which} cat={want_cat} {row}"); }
    }
    for key in want {
        let hit = cat.by_id.get(key).or_else(|| cat.base.as_ref().and_then(|b| b.by_id.get(key)));
        eprintln!("ok-extract: CATALOG {which} cat={} id={} -> {}", key.0, key.1,
            match hit { Some(e) => format!("{} zip={}", e.name, e.extra.get("__zip").map(String::as_str).unwrap_or("-")), None => "ABSENT".into() });
    }
}

pub fn catalog_from_zipmod(path: &Path) -> ChaListCatalog {
    let mut cat = ChaListCatalog::default();
    let zip = path.to_string_lossy().into_owned();
    for (name, bytes) in crate::mods::zipmod_list_files(path) {
        let mut entries = if name.to_ascii_lowercase().ends_with(".unity3d") {
            let mut es = Vec::new();
            for (_n, script) in text_assets_from_bytes(&bytes) {
                es.extend(load_entries_from_bytes(&_n, &script));
            }
            es
        } else {
            load_entries_from_bytes(&name, &bytes)
        };
        // Tag the source zipmod so texture lookup (`png_from_list_entry`) can
        // find mod textures even when the prefab material leaves _MainTex empty.
        for e in entries.iter_mut() {
            e.extra.insert("__zip".to_string(), zip.clone());
        }
        cat.insert_all(entries);
    }
    cat
}

pub(crate) fn text_assets_from_bytes(bundle_bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    crate::oklib::memo_bytes(bundle_bytes, "text_assets", &(), || text_assets_from_bytes_unity(bundle_bytes))
}
fn text_assets_from_bytes_unity(bundle_bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let Ok(bundle) = crate::unity::load_bundle_unbounded(bundle_bytes.to_vec()) else {
        return Vec::new();
    };
    let _ = bundle.data_checked();
    let mut out = Vec::new();
    for file in &bundle.files {
        let Ok(file_bytes) = bundle.extract_file_data(file) else {
            continue;
        };
        let Ok(serialized) = parse_serialized_file(file_bytes) else {
            continue;
        };
        for info in serialized.objects_of_type(TEXT_ASSET) {
            let Ok(object) = UnityObject::from_serialized_file(&serialized, &info) else {
                continue;
            };
            if let Some(parsed) = parse_text_asset_raw(object.raw_data()) {
                if !parsed.1.is_empty() {
                    out.push(parsed);
                }
            }
        }
    }
    out
}

fn align4(n: usize) -> usize {
    (n + 3) & !3
}

fn read_u32_le(data: &[u8], pos: usize) -> Option<u32> {
    data.get(pos..pos + 4)?.try_into().ok().map(u32::from_le_bytes)
}

fn parse_text_asset_raw(data: &[u8]) -> Option<(String, Vec<u8>)> {
    let mut pos = 0usize;
    let name_len = read_u32_le(data, pos)? as usize;
    pos += 4;
    if pos + name_len > data.len() {
        return None;
    }
    let name = String::from_utf8_lossy(&data[pos..pos + name_len]).into_owned();
    pos = align4(pos + name_len);
    let script_len = read_u32_le(data, pos)? as usize;
    pos += 4;
    if pos + script_len > data.len() {
        return None;
    }
    let script = data[pos..pos + script_len].to_vec();
    Some((name, script))
}

fn value_bytes(v: &UnityValue) -> Option<Vec<u8>> {
    match v {
        UnityValue::Bytes(b) => Some(b.clone()),
        UnityValue::String(s) => Some(s.as_bytes().to_vec()),
        UnityValue::Array(arr) => {
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                match item {
                    UnityValue::Integer(n) => out.push(*n as u8),
                    UnityValue::String(s) => out.extend(s.as_bytes()),
                    _ => {}
                }
            }
            if out.is_empty() {
                None
            } else {
                Some(out)
            }
        }
        _ => None,
    }
}

fn map_get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    let map = v.as_map()?;
    for (k, val) in map {
        if k.as_str() == Some(key) {
            return Some(val);
        }
        if let Some(n) = k.as_i64() {
            if n.to_string() == key {
                return Some(val);
            }
        }
    }
    None
}

fn as_i32(v: &Value) -> i32 {
    v.as_i64().unwrap_or(0) as i32
}

fn as_str(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn column_index(keys: &[String], name: &str) -> Option<usize> {
    keys.iter().position(|k| k.eq_ignore_ascii_case(name))
}

fn row_str(row: &[Value], keys: &[String], name: &str) -> String {
    column_index(keys, name)
        .and_then(|i| row.get(i))
        .map(as_str)
        .unwrap_or_default()
}

fn row_i32(row: &[Value], keys: &[String], name: &str) -> i32 {
    column_index(keys, name)
        .and_then(|i| row.get(i))
        .map(as_i32)
        .unwrap_or(0)
}

pub fn parse_chalist(bytes: &[u8]) -> Option<(i32, Vec<ListEntry>)> {
    let val = rmpv::decode::read_value(&mut Cursor::new(bytes)).ok()?;
    let mark = map_get(&val, "mark").map(as_str).unwrap_or_default();
    if !mark.contains("ChaListData") {
        return None;
    }
    let category_no = map_get(&val, "categoryNo").map(as_i32).unwrap_or(0);
    let keys: Vec<String> = map_get(&val, "lstKey")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().map(as_str).collect())
        .unwrap_or_default();
    let mut entries = Vec::new();
    if let Some(dict) = map_get(&val, "dictList").and_then(|v| v.as_map()) {
        for (k, row_v) in dict {
            let id = k.as_i64().unwrap_or(0) as i32;
            let row = match row_v.as_array() {
                Some(a) => a.clone(),
                None => continue,
            };
            let id = if id != 0 { id } else { row_i32(&row, &keys, "ID") };
            let mut extra = HashMap::new();
            for k in &keys {
                let v = row_str(&row, &keys, k);
                if !v.is_empty() {
                    extra.insert(k.clone(), v);
                }
            }
            entries.push(ListEntry {
                category_no,
                id,
                name: row_str(&row, &keys, "Name"),
                main_ab: row_str(&row, &keys, "MainAB"),
                main_data: row_str(&row, &keys, "MainData"),
                main_tex: row_str(&row, &keys, "MainTex"),
                parent: row_str(&row, &keys, "Parent"),
                extra,
            });
        }
    }
    Some((category_no, entries))
}

pub fn text_assets_from_bundle(path: &Path) -> Vec<(String, Vec<u8>)> {
    text_assets_from_bundle_status(path).0
}

/// `text_assets_from_bundle` for a bundle in memory.
pub(crate) fn text_assets_from_bundle_bytes(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    if !crate::oklib::memo_active() { return text_assets_from_bundle_status_unity(bytes.to_vec()).0; }
    crate::oklib::memo_bytes(bytes, "text_assets_status", &(), || text_assets_from_bundle_status_unity(bytes.to_vec())).0
}

fn text_assets_from_bundle_status(path:&Path)->(Vec<(String,Vec<u8>)>,bool){
    let Ok(bytes) = crate::gamefs::read(path) else { return (Vec::new(),false); };
    // Not recording a library: the bytes go to the loader as they are (no second copy).
    if !crate::oklib::memo_active() { return text_assets_from_bundle_status_unity(bytes); }
    crate::oklib::memo_bytes(&bytes, "text_assets_status", &(), || text_assets_from_bundle_status_unity(bytes.clone()))
}
/// OK base library conversion: the same recorded query from bytes.
pub(crate) fn text_assets_status_from_bytes(bytes: &[u8]) {
    let _ = crate::oklib::memo_bytes(bytes, "text_assets_status", &(), || text_assets_from_bundle_status_unity(bytes.to_vec()));
}
fn text_assets_from_bundle_status_unity(bytes:Vec<u8>)->(Vec<(String,Vec<u8>)>,bool){
    let Ok(bundle) = unity_asset_binary::bundle::load_bundle_from_memory(bytes) else {
        return (Vec::new(),false);
    };
    let mut complete = bundle.data_checked().is_ok();
    // Files parsed in place in the decompressed bundle (copying each out held it twice).
    let shared = bundle.data_shared().ok();
    let mut out = Vec::new();
    for file in &bundle.files {
        let serialized = match &shared {
            Some(data) => usize::try_from(file.offset).ok().zip(file.offset.checked_add(file.size).and_then(|end| usize::try_from(end).ok()))
                .ok_or(()).and_then(|(start, end)| unity_asset_binary::asset::SerializedFileParser::from_shared_range(data.clone(), start..end).map_err(|_| ())),
            None => bundle.extract_file_data(file).map_err(|_| ()).and_then(|file_bytes| parse_serialized_file(file_bytes).map_err(|_| ())),
        };
        let Ok(serialized) = serialized else {
            complete=false;
            continue;
        };
        for info in serialized.objects_of_type(TEXT_ASSET) {
            let Ok(object) = UnityObject::from_serialized_file(&serialized, &info) else {
                complete=false;
                continue;
            };
            let props = object.class.properties();
            let from_tree = props.get("m_Name").and_then(|v| v.as_str()).map(|n| n.to_string())
                .and_then(|name| props.get("m_Script").and_then(value_bytes).map(|s| (name, s)));
            let parsed = from_tree.or_else(|| parse_text_asset_raw(object.raw_data()));
            let Some((name, script)) = parsed else {
                complete=false;
                continue;
            };
            if script.is_empty() {
                continue;
            }
            out.push((name, script));
        }
    }
    (out,complete)
}

pub fn parse_csv_list(text: &str, fallback_category: i32) -> Vec<ListEntry> {
    // Mod list CSVs are often written with a UTF-8 BOM; strip it or the leading
    // category-number line fails to parse and every entry lands in category 0.
    let text = text.trim_start_matches('\u{feff}');
    let raw: Vec<&str> = text
        .lines()
        .map(|l| l.trim())
        .filter(|t| !t.is_empty() && !t.starts_with('#'))
        .collect();
    if raw.is_empty() {
        return Vec::new();
    }
    let mut category_no = fallback_category;
    let mut header_idx = 0usize;
    // The first line may be a bare category number, possibly padded with empty
    // columns (`106,,,,`). Detect it from the first comma-separated cell so both
    // `108` and `106,,,` are accepted; otherwise the header itself is row 0.
    let first_cell = raw[0].split(',').next().unwrap_or("").trim();
    if first_cell.parse::<i32>().is_ok() {
        category_no = first_cell.parse().unwrap_or(fallback_category);
        header_idx = raw
            .iter()
            .position(|l| l.contains("ID") && l.contains(','))
            .unwrap_or(0);
    }
    let Some(header) = raw.get(header_idx) else {
        return Vec::new();
    };
    let cols: Vec<String> = header.split(',').map(|s| s.trim().to_string()).collect();
    let idx = |name: &str| cols.iter().position(|c| c.eq_ignore_ascii_case(name));
    let Some(id_i) = idx("ID") else {
        return Vec::new();
    };
    let name_i = idx("Name");
    let ab_i = idx("MainAB");
    let data_i = idx("MainData");
    let tex_i = idx("MainTex");
    let cat_i = idx("Category")
        .or_else(|| idx("categoryNo"))
        .or_else(|| idx("CategoryNo"));
    let mut out = Vec::new();
    for line in raw.iter().skip(header_idx + 1) {
        if line.parse::<i32>().is_ok() && !line.contains(',') {
            continue;
        }
        if !line.contains(',') {
            continue;
        }
        let cells: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
        if cells.get(id_i).map(|s| s.eq_ignore_ascii_case("ID")).unwrap_or(false) {
            continue;
        }
        let id: i32 = cells.get(id_i).and_then(|s| s.parse().ok()).unwrap_or(0);
        if id == 0 && cells.get(id_i).map(|s| *s != "0").unwrap_or(true) {
            continue;
        }
        let category_no = cat_i
            .and_then(|i| cells.get(i))
            .and_then(|s| s.parse().ok())
            .unwrap_or(category_no);
        let parent_i = idx("Parent");
        let mut extra = HashMap::new();
        for (i, col) in cols.iter().enumerate() {
            if let Some(v) = cells.get(i) {
                if !v.is_empty() {
                    extra.insert(col.clone(), (*v).to_string());
                }
            }
        }
        out.push(ListEntry {
            category_no,
            id,
            name: name_i.and_then(|i| cells.get(i)).unwrap_or(&"").to_string(),
            main_ab: ab_i.and_then(|i| cells.get(i)).unwrap_or(&"").to_string(),
            main_data: data_i.and_then(|i| cells.get(i)).unwrap_or(&"").to_string(),
            main_tex: tex_i.and_then(|i| cells.get(i)).unwrap_or(&"").to_string(),
            parent: parent_i.and_then(|i| cells.get(i)).unwrap_or(&"").to_string(),
            extra,
        });
    }
    out
}

pub fn load_entries_from_bytes(name: &str, bytes: &[u8]) -> Vec<ListEntry> {
    if name.to_ascii_lowercase().ends_with(".csv") {
        let text = String::from_utf8_lossy(bytes);
        return parse_csv_list(&text, 0);
    }
    if let Some((_cat, entries)) = parse_chalist(bytes) {
        return entries;
    }
    Vec::new()
}

mod catalog_cache;

pub(crate) fn load_characustom_dir_shared(dir:&Path)->std::sync::Arc<ChaListCatalog>{
    // The same catalogue in every open of a view (crate::view_memo): a library's list folder is not a real one, so
    // the change-watched cache below cannot keep it and every open parsed it again (~30 ms).
    crate::view_memo(format!("characustom|{}", dir.display()), || {
        static CACHE:std::sync::OnceLock<std::sync::Mutex<catalog_cache::Cache>>=std::sync::OnceLock::new();
        match CACHE.get_or_init(Default::default).lock(){
            Ok(mut cache)=>cache.get(dir,load_characustom_dir_uncached),
            // A poisoned cache is never a reason to return stale or empty data.
            Err(_)=>std::sync::Arc::new(load_characustom_dir_uncached(dir).0),
        }
    })
}

pub fn load_characustom_dir(dir: &Path) -> ChaListCatalog {
    (*load_characustom_dir_shared(dir)).clone()
}

fn load_characustom_dir_uncached(dir: &Path) -> (ChaListCatalog,bool) {
    let mut cat = ChaListCatalog::default();
    let Ok(rd) = crate::gamefs::read_dir(dir) else {
        return (cat,false);
    };
    let mut complete=true;
    for entry in rd {
        let Ok(entry)=entry else{complete=false;continue};
        let path = entry.path();
        if path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("unity3d"))
            .unwrap_or(false)
        {
            let (assets,ok)=text_assets_from_bundle_status(&path);complete&=ok;
            for (_name, bytes) in assets {
                if let Some((_cat, entries)) = parse_chalist(&bytes) {
                    for e in entries {
                        cat.by_id.entry((e.category_no, e.id)).or_insert(e);
                    }
                }else{complete=false;}
            }
        }
    }
    (cat,complete)
}

/// Signature of a mods tree's zipmod list (paths, sizes, times), for per-process memos.
pub(crate) fn zip_list_sig(mods_dir: &Path) -> u64 {let _spot=crate::profile::spot("view: zip_list_sig");
    // The same in every open of a view (crate::view_memo): several memo keys of each open ask for it.
    // OK_PROFILE, over 5 ms: which tree this costs, with the fallback generation (one per open). `SPOT view:
    // zip_list_sig` says only how much six asks cost between them, and that read as "six walks" when it is in fact
    // two trees -- the installation's `mods/` and the library's recorded one -- worked out once each while the other
    // four asks are already free. The installation's is worked out again on every open; §十三 of
    // Docs/CARD_OPEN_PERF_20261117.md has the anatomy and what a per-open memo did and did not buy.
    // `profile::line`, not `eprintln!`: the card reader's game process inherits a stderr nobody keeps, so an
    // `eprintln!` read-out is lost in the one place this is needed (2026-11-25).
    let began = std::time::Instant::now();
    let sig = crate::view_memo(format!("zip_list_sig|{}", mods_dir.display()), || zip_list_sig_view(mods_dir));
    let ms = began.elapsed().as_secs_f64() * 1000.;
    if ms >= 5. && std::env::var_os("OK_PROFILE").is_some() {
        crate::profile::line(format!("ok-extract: PROFILE view sig {} {ms:.1}ms generation={}",
            mods_dir.display(), crate::gamefs::fallback_generation()));
    }
    sig
}

fn zip_list_sig_view(mods_dir: &Path) -> u64 {
    if let Some(tree) = crate::mods::watched_tree_zips(mods_dir) { return tree.1; }
    // A replaying library's recorded tree only changes with the mounted card pack and the zipmod fallback (the card's
    // directory and the archives it names): walking and stating its ~7000 archives for every memo key (several per
    // open) cost ~0.1 s each time. Keyed on the pack only, the first card's tree stayed for every later one: a card
    // whose zipmod lies beside it, opened after another card, found none of its GUIDs (花火's skirt, gloves and
    // head pieces, 2026-11-12).
    if crate::oklib::active().is_some_and(|s| s.mode == crate::oklib::Mode::Replay) && mods_dir.canonicalize().is_err() {
        use std::sync::Mutex;
        static MEMO: Mutex<Vec<(std::path::PathBuf, String, u64)>> = Mutex::new(Vec::new());
        let pack = format!("{}\n{}", crate::oklib::mounted_pack_identity(), crate::gamefs::fallback_identity());
        if let Some((_, _, sig)) = MEMO.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(d, p, _)| d == mods_dir && *p == pack) { return *sig; }
        // OK_PROFILE: the walk of the recorded tree against the signing of it. The two answer different questions --
        // "how long does the gateway take to list ~7300 synthesized entries" and "how long to ask it for each one's
        // size" -- and the first open of a process pays far more than the later ones for the same work (§十五).
        let began = std::time::Instant::now();
        let mut zips = crate::mods::all_zipmods(mods_dir);
        zips.sort();
        let walked = began.elapsed();
        let sig = catalog_sig(&zips);
        if std::env::var_os("OK_PROFILE").is_some() {
            crate::profile::line(format!("ok-extract: PROFILE view sig recorded {} archives={} walk={:.1}ms sign={:.1}ms",
                mods_dir.display(), zips.len(), walked.as_secs_f64() * 1000., (began.elapsed() - walked).as_secs_f64() * 1000.));
        }
        let mut memo = MEMO.lock().unwrap_or_else(|e| e.into_inner());
        if memo.len() >= 32 { memo.remove(0); }
        memo.push((mods_dir.to_path_buf(), pack, sig));
        return sig;
    }
    let mut zips = crate::mods::all_zipmods(mods_dir);
    zips.sort();
    catalog_sig(&zips)
}

pub(crate) fn catalog_sig(zips: &[std::path::PathBuf]) -> u64 {
    fold_sig(zips.iter().map(|p| (p, None)))
}

/// The same signature from a walk that kept each archive's size and time, so the tree is not stated a second time
/// (`mods::ZipStat`). The value is the same as `catalog_sig`'s whenever the two agree about a file, and it is part of
/// a cache file's name (`load_mods_catalog`), so the arithmetic below stays one function for both.
pub(crate) fn catalog_sig_stats(zips: &[(std::path::PathBuf, crate::mods::ZipStat)]) -> u64 {
    let eager = crate::gamefs::eager_tree_stat();
    fold_sig(zips.iter().map(|(p, stat)| (p, stat.filter(|_| !eager))))
}

fn fold_sig<'a>(zips: impl Iterator<Item = (&'a std::path::PathBuf, crate::mods::ZipStat)>) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for (p, stat) in zips {
        let s = p.to_string_lossy();
        for b in s.as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        let stat = stat.or_else(|| {
            let m = crate::gamefs::metadata(p).ok()?;
            Some((m.len(), m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(u64::MAX, |d| d.as_secs())))
        });
        if let Some((len, modified)) = stat {
            h ^= len;
            h = h.wrapping_mul(0x100000001b3);
            // `u64::MAX` marks "the file is there, its time is not readable": the old arithmetic folded nothing in
            // that case, and an unreadable time is what it saw as well.
            if modified != u64::MAX {
                h ^= modified;
                h = h.wrapping_mul(0x100000001b3);
            }
        }
    }
    h
}

fn value_clean(s: &str) -> String {
    s.replace('|', "/").replace(['\n', '\r', '\t'], " ")
}

fn serialize_catalog(cat: &ChaListCatalog) -> String {
    let mut s = String::new();
    for ((c, id), e) in &cat.by_id {
        let extra: Vec<String> = e
            .extra
            .iter()
            .map(|(k, v)| format!("{}={}", value_clean(k), value_clean(v)))
            .collect();
        s.push_str(&format!(
            "{}|{}|{}|{}|{}|{}|{}|{}\n",
            c,
            id,
            value_clean(&e.name),
            value_clean(&e.main_ab),
            value_clean(&e.main_data),
            value_clean(&e.main_tex),
            value_clean(&e.parent),
            extra.join(";")
        ));
    }
    s
}

pub(crate) fn catalog_from_cache_tsv(path: &std::path::Path) -> Option<ChaListCatalog> {
    let text = crate::gamefs::read_to_string(path).ok()?;
    Some(parse_catalog(&text))
}

fn parse_catalog(text: &str) -> ChaListCatalog {
    let mut cat = ChaListCatalog::default();
    for line in text.lines() {
        let f: Vec<&str> = line.split('|').collect();
        if f.len() < 7 {
            continue;
        }
        let Ok(c) = f[0].parse::<i32>() else { continue };
        let Ok(id) = f[1].parse::<i32>() else { continue };
        let mut extra = HashMap::new();
        for kv in f[7].split(';') {
            if let Some((k, v)) = kv.split_once('=') {
                if !k.is_empty() {
                    extra.insert(k.to_string(), v.to_string());
                }
            }
        }
        cat.by_id.entry((c, id)).or_insert(ListEntry {
            category_no: c,
            id,
            name: f[2].to_string(),
            main_ab: f[3].to_string(),
            main_data: f[4].to_string(),
            main_tex: f[5].to_string(),
            parent: f[6].to_string(),
            extra,
        });
    }
    cat
}

/// All character-custom lists from every installed zipmod (cached on disk).
/// Needed to resolve mod-only ids (face textures, clothes, hair) that are not
/// referenced by the card's KKEx resolves.
/// load_mods_catalog without a copy per call: the SQL catalogue as it is held, or one merged catalogue per mods tree
/// (zip list, mounted card pack) kept for the process. A card open used to copy the full catalogue (~0.8 s).
pub fn load_mods_catalog_shared(mods_dir: &Path) -> std::sync::Arc<ChaListCatalog> {let _spot=crate::profile::spot("view: mods catalog");
    // The same catalogue in every open of a view (crate::view_memo); its lookups still record their answers.
    crate::view_memo(format!("mods_catalog|{}", mods_dir.display()), || load_mods_catalog_view(mods_dir))
}

fn load_mods_catalog_view(mods_dir: &Path) -> std::sync::Arc<ChaListCatalog> {
    use std::sync::Arc;
    // An OK card answering its catalogue questions (tree_answers.rs): no archive of the tree is read for them.
    if let Some(table) = crate::tree_answers::table().filter(|t| t.contains_key(&("cat-view".to_owned(), Vec::new()))) {
        let rebased = |entry: Option<ListEntry>| entry.map(|mut e| {
            if let Some(zip) = e.extra.get("__zip") {
                let zip = crate::tree_answers::rebase(mods_dir, zip).to_string_lossy().into_owned();
                e.extra.insert("__zip".into(), zip);
            }
            e
        });
        let (mut get, mut slot) = (HashMap::new(), HashMap::new());
        for ((kind, key), value) in table.iter() {
            let Ok(entry) = bincode::deserialize::<Option<ListEntry>>(value) else { continue };
            match kind.as_str() {
                "cat" => if let Ok(k) = bincode::deserialize::<(i32, i32)>(key) { get.insert(k, rebased(entry)); },
                "cat-slot" => if let Ok(k) = bincode::deserialize::<(i32, i32, i32)>(key) { slot.insert(k, rebased(entry)); },
                _ => {}
            }
        }
        let strict = crate::okstrict::active().is_some();
        if std::env::var_os("OK_DEBUG_CATALOG").is_some() {
            eprintln!("ok-extract: CATALOG answers cat={} cat-slot={} (the card's own, replayed)", get.len(), slot.len());
            for (k, v) in get.iter() {
                if std::env::var("OK_DEBUG_CATALOG").is_ok_and(|w| w.split(',').any(|p| p.trim() == format!("{}:{}", k.0, k.1))) {
                    eprintln!("ok-extract: CATALOG answers cat={} id={} -> {}", k.0, k.1,
                        v.as_ref().map(|e| format!("{} zip={}", e.name, e.extra.get("__zip").map(String::as_str).unwrap_or("-"))).unwrap_or_else(|| "recorded as absent".into()));
                }
            }
        }
        let tree = TreeCatalog { mods_dir: mods_dir.to_path_buf(), get, slot, record: false, strict, full: Default::default() };
        return Arc::new(ChaListCatalog { tree: Some(Arc::new(tree)), ..Default::default() });
    }
    // An OK card's strict open that has no catalogue answers: nothing of the tree (okstrict.rs). (Converting records them.)
    if crate::okstrict::active().is_some() && !crate::tree_answers::recording() {
        crate::okstrict::gap(|| "okLt cat-view".into());
        return Arc::new(ChaListCatalog::default());
    }
    let full = crate::okstrict::scanning(|| load_mods_catalog_tree(mods_dir));
    // Recording an OK card's answers: the same catalogue, every question logged.
    if crate::tree_answers::recording() {
        crate::tree_answers::record("cat-view", &[], &());
        let tree = TreeCatalog { mods_dir: mods_dir.to_path_buf(), get: HashMap::new(), slot: HashMap::new(), record: true, strict: false, full: full.into() };
        return Arc::new(ChaListCatalog { tree: Some(Arc::new(tree)), ..Default::default() });
    }
    full
}

/// `load_mods_catalog_shared` from the tree itself.
fn load_mods_catalog_tree(mods_dir: &Path) -> std::sync::Arc<ChaListCatalog> {
    use std::sync::{Arc, Mutex};
    if let Some(cat) = crate::sqlcache::mods_catalog_shared(mods_dir) {
        return cat;
    }
    let mut zips = crate::mods::all_zipmods(mods_dir);
    zips.sort();
    let key = (mods_dir.to_path_buf(), catalog_sig(&zips), crate::oklib::mounted_pack_mods_identity());
    static MEMO: Mutex<Vec<((std::path::PathBuf, u64, String), Arc<Vec<std::path::PathBuf>>, Arc<ChaListCatalog>)>> = Mutex::new(Vec::new());
    use crate::memosnap::{RES,get,put};
    let memo_key = format!("catalog\n{:?}", key);
    let record = |cat: &ChaListCatalog| put(RES, memo_key.as_bytes(), || {
        let mut list: Vec<((i32, i32), &ListEntry)> = cat.entries().map(|e| ((e.category_no, e.id), e)).collect();
        list.sort_by_key(|e| e.0);
        bincode::serialize(&list).ok()
    });
    if let Some((_, _, hit)) = MEMO.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, _, _)| *k == key) {
        record(hit);
        return Arc::clone(hit);
    }
    // Replayed from the card (OK_CARD_MEMO=res).
    let replayed = get(RES, memo_key.as_bytes()).and_then(|b| bincode::deserialize::<Vec<((i32, i32), ListEntry)>>(&b).ok())
        .map(|list| ChaListCatalog { by_id: list.into_iter().collect(), ..Default::default() });
    let layered = if replayed.is_none() && crate::first_load_option("A3") && crate::oklib::active().is_some() {
        let memo = MEMO.lock().unwrap_or_else(|e| e.into_inner());
        memo.iter().rev().filter(|(k, _, c)| k.0 == key.0 && c.base.is_none())
            .find(|(_, base_zips, _)| base_zips.iter().all(|z| zips.binary_search(z).is_ok()))
            .map(|(_, base_zips, base)| (Arc::clone(base_zips), Arc::clone(base)))
    } else { None };
    let layered = layered.and_then(|(base_zips, base)| layered_catalog(&zips, &base_zips, base));
    let built = if replayed.is_some() { "replayed" } else if layered.is_some() { "layered" } else { "view-or-tree" };
    let cat = Arc::new(replayed.or(layered).unwrap_or_else(|| view_catalog(mods_dir, &zips).unwrap_or_else(|| load_mods_catalog(mods_dir))));
    debug_catalog(built, &cat);
    record(&cat);
    let mut memo = MEMO.lock().unwrap_or_else(|e| e.into_inner());
    if memo.len() >= 8 { memo.remove(0); }
    memo.push((key, Arc::new(zips), Arc::clone(&cat)));
    cat
}

/// OK_FIRSTLOAD=A3: a mounted card pack adds a few archives to the prewarmed view. Merging the whole view again
/// cloned every entry (~0.2 s on a card's first open); keep the prewarmed catalogue and hold only the entries an
/// added archive wins. The first archive in sorted path order still wins a list id (`view_catalog`).
fn layered_catalog(zips: &[std::path::PathBuf], base_zips: &[std::path::PathBuf], base: std::sync::Arc<ChaListCatalog>) -> Option<ChaListCatalog> {
    let t = std::time::Instant::now();
    let added: Vec<&std::path::PathBuf> = zips.iter().filter(|z| base_zips.binary_search(z).is_err()).collect();
    let parts: Vec<std::sync::Arc<ChaListCatalog>> = added.iter().map(|zip| tagged_zip_catalog(zip)).collect();
    let by_id = layer_entries(&base, added.iter().map(|z| z.as_path()).zip(parts.iter().map(|p| &**p)))?;
    if std::env::var_os("OK_PROFILE").is_some() {
        eprintln!("ok-extract: layered catalog added_zips={} entries={} ms={:.1}", added.len(), by_id.len(), t.elapsed().as_secs_f64() * 1000.0);
    }
    Some(ChaListCatalog { by_id, base: Some(base), ..Default::default() })
}

/// The entries the added archives (in sorted path order, each with its own list) win over `base`, the merged view of
/// the other archives: an id `base` lacks, or one whose base winner's archive sorts after the added one. None when a
/// base entry has no archive tag to compare.
fn layer_entries<'a>(base: &ChaListCatalog, added: impl Iterator<Item = (&'a Path, &'a ChaListCatalog)>) -> Option<HashMap<(i32, i32), ListEntry>> {
    let mut by_id: HashMap<(i32, i32), ListEntry> = HashMap::new();
    for (zip, part) in added {
        for (k, e) in part.by_id.iter() {
            if by_id.contains_key(k) { continue; }
            match base.by_id.get(k) {
                Some(winner) => {
                    let w_zip = Path::new(winner.extra.get("__zip")?);
                    if (!crate::gamefs::library_zip_unbacked(zip) && crate::gamefs::library_zip_unbacked(w_zip)) || zip < w_zip {
                        by_id.insert(*k, e.clone());
                    }
                }
                None => { by_id.insert(*k, e.clone()); }
            }
        }
    }
    Some(by_id)
}

/// One zipmod's list entries, each tagged with its archive (`__zip`).
fn tagged_zip_catalog(p: &Path) -> std::sync::Arc<ChaListCatalog> {
    crate::gamefs::zip_memo("catalog_tagged", p, || {
        let mut part = catalog_from_zipmod(p);
        for e in part.by_id.values_mut() { e.extra.insert("__zip".to_string(), p.to_string_lossy().into_owned()); }
        std::sync::Arc::new(part)
    })
}

/// A library session's mods view (the recorded tree, as a mounted card pack lists it): every archive's tagged
/// entries are remembered (`tagged_zip_catalog`), so a view only merges them, cloning each winning entry once. The
/// first archive in sorted path order wins a list id, as in `load_mods_catalog`. Cloning every archive's whole list
/// first, as that does, cost ~0.5 s for each card whose pack changes the view. None outside a library session.
fn view_catalog(_mods_dir: &Path, zips: &[std::path::PathBuf]) -> Option<ChaListCatalog> {
    if crate::oklib::active().is_none() { return None; }
    let t = std::time::Instant::now();
    // Archives the replaying library records cannot change: their tagged lists are kept by path (one index
    // lookup for all of them instead of a `zip_memo` round per archive).
    use std::sync::Mutex;
    static RECORDED: Mutex<Option<HashMap<std::path::PathBuf, std::sync::Arc<ChaListCatalog>>>> = Mutex::new(None);
    let recorded = crate::gamefs::library_records_zips(zips);
    // Kept across processes as each archive's tagged entries (oklib::library_scan_load).
    type Saved = HashMap<std::path::PathBuf, Vec<ListEntry>>;
    let known: Vec<Option<std::sync::Arc<ChaListCatalog>>> = {
        let mut map = RECORDED.lock().unwrap_or_else(|e| e.into_inner());
        if map.is_none() {
            *map = crate::oklib::library_scan_load::<Saved>("zip-catalogs-v1").map(|saved| saved.into_iter().map(|(p, entries)| {
                let mut part = ChaListCatalog::default();
                for e in entries { part.by_id.insert((e.category_no, e.id), e); }
                (p, std::sync::Arc::new(part))
            }).collect());
        }
        zips.iter().zip(&recorded).map(|(p, r)| if *r { map.as_ref().and_then(|m| m.get(p).cloned()) } else { None }).collect()
    };
    let fresh_recorded = recorded.iter().zip(&known).any(|(r, k)| *r && k.is_none());
    let parts: Vec<std::sync::Arc<ChaListCatalog>> = {
        use rayon::prelude::*;
        crate::oklib::pack_parallel(|| zips.par_iter().zip(known.into_par_iter()).map(|(p, k)| k.unwrap_or_else(|| tagged_zip_catalog(p))).collect())
    };
    {
        let mut map = RECORDED.lock().unwrap_or_else(|e| e.into_inner());
        let map = map.get_or_insert_with(HashMap::new);
        for ((p, r), part) in zips.iter().zip(&recorded).zip(&parts) { if *r { map.entry(p.clone()).or_insert_with(|| part.clone()); } }
        if fresh_recorded {
            let saved: Saved = map.iter().map(|(p, part)| (p.clone(), part.by_id.values().cloned().collect())).collect();
            crate::oklib::library_scan_save("zip-catalogs-v1", &saved);
        }
    }
    let read = t.elapsed();
    let unbacked = crate::gamefs::library_zips_unbacked(zips);
    let mut cat = ChaListCatalog::default();
    cat.by_id.reserve(parts.iter().map(|p| p.by_id.len()).max().unwrap_or(0) * 4);
    for (part, u) in parts.iter().zip(&unbacked) {
        if !*u {
            for (k, e) in part.by_id.iter() { cat.by_id.entry(*k).or_insert_with(|| e.clone()); }
        }
    }
    for (part, u) in parts.iter().zip(&unbacked) {
        if *u {
            for (k, e) in part.by_id.iter() { cat.by_id.entry(*k).or_insert_with(|| e.clone()); }
        }
    }
    if std::env::var_os("OK_PROFILE").is_some() {
        eprintln!("ok-extract: view catalog zips={} entries={} parts_ms={:.1} merge_ms={:.1}", zips.len(), cat.by_id.len(),
            read.as_secs_f64() * 1000.0, (t.elapsed() - read).as_secs_f64() * 1000.0);
    }
    debug_catalog("view", &cat);
    Some(cat)
}

pub fn load_mods_catalog(mods_dir: &Path) -> ChaListCatalog {
    if let Some(cat) = crate::sqlcache::mods_catalog(mods_dir) {
        return cat;
    }
    let mut zips = crate::mods::all_zipmods(mods_dir);
    zips.sort();
    let sig = catalog_sig(&zips);
    let cache = mods_dir.join(format!(".ok_list_cache_v2_{sig:016x}.tsv"));
    if let Ok(text) = crate::gamefs::read_to_string(&cache) {
        return parse_catalog(&text);
    }
    let mut cat = ChaListCatalog::default();
    for p in &zips {
        // Library sessions parse each recorded archive's lists once (a card's own zipmods every time).
        let mut part = (*crate::gamefs::library_zip_memo("catalog", p, || std::sync::Arc::new(catalog_from_zipmod(p)))).clone();
        for e in part.by_id.values_mut() {
            e.extra
                .insert("__zip".to_string(), p.to_string_lossy().into_owned());
        }
        for (k, e) in part.by_id {
            cat.by_id.entry(k).or_insert(e);
        }
    }
    let _ = std::fs::write(&cache, serialize_catalog(&cat));
    cat
}

#[cfg(test)]
mod tests {

    /// **A diagnostic denominator may not be a question.** `ids_at_hand` exists because the one place
    /// that wanted a denominator reached for `entries()`, which on an OK card's catalogue is itself a
    /// recorded question (`okLt cat: every entry`) and on a deferred one builds the whole mods tree.
    /// The moment a second lookup began reporting its misses, **every OK-card open failed** -- ten
    /// tests, each "the OK card has 1 unanswered question(s) its open needs ... okLt cat: every entry"
    /// (2026-12-04). Those ten are the behavioural gate; this one is the invariant, so the next person
    /// does not have to rediscover it from a wall of unrelated failures.
    ///
    /// The negative control is the second half: a view that is **not** plain must answer `None`, and
    /// the caller must print that as `?`. An empty list would read as "this category holds nothing".
    #[test]
    fn a_deferred_or_recorded_view_will_not_be_enumerated_for_a_denominator() {
        let mut plain = ChaListCatalog::default();
        plain.by_id.insert((420, 3), ListEntry { category_no: 420, id: 3, ..Default::default() });
        plain.by_id.insert((420, 1), ListEntry { category_no: 420, id: 1, ..Default::default() });
        plain.by_id.insert((410, 9), ListEntry { category_no: 410, id: 9, ..Default::default() });
        assert_eq!(plain.ids_at_hand(420), Some(vec![1, 3]), "a plain view says, and only for that category");

        let mut deferred = plain.clone();
        deferred.deferred = Some(std::sync::Arc::new(DeferredMods::default()));
        assert_eq!(deferred.ids_at_hand(420), None,
            "a deferred view must not be enumerated for a diagnostic: that builds the whole mods tree");
    }
    use super::*;
    use std::path::PathBuf;

    /// The walk's own size and time give the same signature as stating every archive again, and an archive the walk
    /// could not stat (a link, or a read that failed) still gets its size and time from the gateway. The value is in
    /// a cache file's name (`load_mods_catalog`), so the two must not drift apart.
    #[test]
    fn a_walk_kept_signature_equals_the_stating_one() {
        let dir = std::env::temp_dir().join(format!("ok-catalog-sig-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let paths: Vec<PathBuf> = (0..3).map(|i| {
            let path = dir.join(format!("{i:02}.zipmod"));
            std::fs::write(&path, vec![b'x'; 10 + i * 7]).unwrap();
            path
        }).collect();
        let kept: Vec<(PathBuf, crate::mods::ZipStat)> = paths.iter().map(|p| {
            let m = std::fs::metadata(p).unwrap();
            (p.clone(), Some((m.len(), m.modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs())))
        }).collect();
        let stating = catalog_sig(&paths);
        assert_eq!(catalog_sig_stats(&kept), stating);
        let none: Vec<(PathBuf, crate::mods::ZipStat)> = paths.iter().map(|p| (p.clone(), None)).collect();
        assert_eq!(catalog_sig_stats(&none), stating);
        // A file the walk saw and the signature cannot: the path still counts, as before.
        let gone = dir.join("zz.zipmod");
        let mut with_gone = paths.clone(); with_gone.push(gone.clone());
        let mut kept_gone = kept.clone(); kept_gone.push((gone, None));
        assert_eq!(catalog_sig_stats(&kept_gone), catalog_sig(&with_gone));
        assert_ne!(catalog_sig_stats(&kept_gone), stating);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// OK_FIRSTLOAD=A3: the prewarmed view plus `layer_entries` answers every lookup (get, get_slot's fallbacks) as
    /// the full merge of all archives does (first archive in sorted path order wins), whatever archives the card adds.
    #[test]
    fn layered_view_equals_full_merge() {
        let mut seed = 0x9e3779b97f4a7c15u64;
        let mut next = |n: u64| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed % n };
        for round in 0..200 {
            let count = 2 + next(8) as usize;
            let mut zips: Vec<PathBuf> = (0..count).map(|i| PathBuf::from(format!("C:/mods/{}/{:02}.zipmod", ["a", "b", "c"][next(3) as usize], i))).collect();
            zips.sort(); zips.dedup();
            let parts: Vec<ChaListCatalog> = zips.iter().map(|zip| {
                let mut part = ChaListCatalog::default();
                for _ in 0..next(12) {
                    let (c, id) = (100 + next(3) as i32, next(10) as i32);
                    let mut e = ListEntry { category_no: c, id, name: format!("{}-{c}-{id}", zip.display()), ..Default::default() };
                    e.extra.insert("__zip".into(), zip.to_string_lossy().into_owned());
                    part.by_id.entry((c, id)).or_insert(e);
                }
                part
            }).collect();
            let merge = |pick: &dyn Fn(usize) -> bool| {
                let mut cat = ChaListCatalog::default();
                for (i, part) in parts.iter().enumerate() { if pick(i) { for (k, e) in &part.by_id { cat.by_id.entry(*k).or_insert_with(|| e.clone()); } } }
                cat
            };
            let added: Vec<usize> = (0..zips.len()).filter(|_| next(3) == 0).collect();
            let full = merge(&|_| true);
            let base = std::sync::Arc::new(merge(&|i| !added.contains(&i)));
            let layer = layer_entries(&base, added.iter().map(|&i| (zips[i].as_path(), &parts[i]))).expect("tagged base");
            let view = ChaListCatalog { by_id: layer, base: Some(base), ..Default::default() };
            for c in 99..104 { for id in -1..11 {
                assert_eq!(view.get(c, id).map(|e| &e.name), full.get(c, id).map(|e| &e.name), "round {round} get {c} {id}");
                for local in [0, 3] {
                    assert_eq!(view.get_slot(c, id, local).map(|e| &e.name), full.get_slot(c, id, local).map(|e| &e.name), "round {round} slot {c} {id} {local}");
                }
            } }
            assert_eq!(view.entries().count(), full.by_id.len(), "round {round} entries");
        }
    }

    #[test]
    fn dump_cus_pose() {
        let p = crate::test_support::game_path(r"\abdata\custom\customscenelist\00.unity3d");
        for (name, bytes) in text_assets_from_bundle(&p) {
            let s = String::from_utf8_lossy(&bytes);
            eprintln!(
                "ok-extract: asset name={name} len={} text_preview={}",
                bytes.len(),
                s.chars().take(300).collect::<String>().replace('\n', "|")
            );
        }
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn dump_face_categories() {
        let dir = crate::test_support::game_path(r"\abdata\list\characustom");
        if !dir.ok_is_dir() {
            return;
        }
        let cat = load_characustom_dir(&dir);
        let mut counts = std::collections::BTreeMap::<i32, usize>::new();
        for ((c, _), _) in &cat.by_id {
            *counts.entry(*c).or_insert(0) += 1;
        }
        eprintln!("ok-extract: characustom total={} categories={:?}", cat.by_id.len(), counts);
        for c in [406, 407, 408, 409, 412, 413, 414, 415] {
            let e = cat.by_id.values().find(|e| e.category_no == c);
            eprintln!(
                "ok-extract: cat {c} present={} sample={:?}",
                e.is_some(),
                e.map(|e| (e.id, e.main_ab.clone(), e.main_tex.clone()))
            );
            if let Some(e) = e {
                eprintln!("ok-extract: cat {c} extra={:?}", e.extra);
            }
        }
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn dump_face_tex_names() {
        let p = crate::test_support::game_path(r"\abdata\chara\mt_eyebrow_00.unity3d");
        let bytes = crate::gamefs::read(&p).expect("read eyebrow ab");
        let bundle = unity_asset_binary::bundle::load_bundle_from_memory(bytes).expect("bundle");
        let _ = bundle.data_checked();
        let mut names = Vec::new();
        for file in &bundle.files {
            let Ok(fb) = bundle.extract_file_data(file) else { continue };
            let Ok(ser) = unity_asset_binary::asset::parse_serialized_file(fb) else { continue };
            for info in ser.objects_of_type(28) {
                if let Ok(obj) = unity_asset_decode::object::UnityObject::from_serialized_file(&ser, &info) {
                    names.push(obj.name().unwrap_or_default());
                }
            }
        }
        eprintln!("ok-extract: eyebrow TEX count={} names={:?}", names.len(), names);
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn dump_chalist_sample() {
        let path = crate::test_support::game_path(r"\abdata\list\characustom\00.unity3d");
        assert!(path.ok_exists(), "missing {path:?}");
        let bundle = unity_asset_binary::bundle::load_bundle(&path).expect("load bundle");
        let _ = bundle.data_checked();
        let mut class_ids = std::collections::BTreeMap::<i32, usize>::new();
        let mut names = Vec::new();
        for file in &bundle.files {
            names.push(file.name.clone());
            let Ok(file_bytes) = bundle.extract_file_data(file) else {
                continue;
            };
            let Ok(serialized) = parse_serialized_file(file_bytes) else {
                continue;
            };
            for info in &serialized.objects {
                *class_ids.entry(info.type_id).or_insert(0) += 1;
            }
        }
        eprintln!("files={names:?} class_ids={class_ids:?}");
        let assets = text_assets_from_bundle(&path);
        assert!(
            !assets.is_empty(),
            "no text assets files={names:?} class_ids={class_ids:?}"
        );
        let mut reports = Vec::new();
        for (name, bytes) in assets.iter().take(8) {
            let parsed = parse_chalist(bytes);
            reports.push(format!(
                "{name} bytes={} parsed={}",
                bytes.len(),
                parsed
                    .as_ref()
                    .map(|(c, e)| format!("cat={c} n={}", e.len()))
                    .unwrap_or_else(|| "no".into())
            ));
            if parsed.is_none() {
                let preview: String = bytes.iter().take(80).map(|b| {
                    if b.is_ascii_graphic() || *b == b' ' { *b as char } else { '.' }
                }).collect();
                reports.push(format!("  preview={preview}"));
                if let Ok(v) = rmpv::decode::read_value(&mut Cursor::new(bytes.as_slice())) {
                    reports.push(format!("  rmpv={}", v.to_string().chars().take(240).collect::<String>()));
                }
            }
        }
        std::fs::create_dir_all(crate::test_support::project_path!("Saved/spike")).ok();
        std::fs::write(
            crate::test_support::project_path!("Saved/spike/chalist_dump.txt"),
            reports.join("\n"),
        )
        .ok();
        eprintln!("{}", reports.join("\n"));
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn dump_all_categories_and_card() {
        let dir = crate::test_support::game_path(r"\abdata\list\characustom");
        let cat = load_characustom_dir(&dir);
        let mut by_cat: std::collections::BTreeMap<i32, Vec<String>> = std::collections::BTreeMap::new();
        for ((c, id), e) in &cat.by_id {
            if id == &0 || id == &1 {
                by_cat.entry(*c).or_default().push(format!("id={id} {} ab={} data={}", e.name, e.main_ab, e.main_data));
            }
        }
        let mut lines = vec![format!("entries={}", cat.by_id.len())];
        for (c, rows) in &by_cat {
            lines.push(format!("cat {c}: {}", rows.join(" | ")));
        }
        let card_path = crate::test_support::game_path(r"\UserData\chara\female\KK_091207.png");
        if card_path.ok_exists() {
            let card = crate::card::parse_card(&card_path).expect("card");
            lines.push(format!(
                "card head={} hair={:?} clothes={:?} shapeF={} shapeB={} acc={} uar={}",
                card.head_id,
                card.hair_ids,
                card.clothes_ids,
                card.shape_face.len(),
                card.shape_body.len(),
                card.accessory.len(),
                card.resolves.len()
            ));
            for r in card.resolves.iter().take(40) {
                lines.push(format!(
                    "  uar cat={} slot={} local={} prop={} guid={} name={}",
                    r.category_no, r.slot, r.local_slot, r.property, r.mod_id, r.name
                ));
            }
        }
        std::fs::write(crate::test_support::project_path!("Saved/spike/chalist_cats.txt"), lines.join("\n")).ok();
        eprintln!("{}", lines.join("\n"));
        assert!(!cat.by_id.is_empty());
    }

    #[test]
    fn parse_sideloader_csv_category_then_path() {
        let text = "210\n0\nAssets/Illusion/assetbundle/chara/list/characustom/00/cpo_jacket_a_00.bytes\nID,Kind,Possess,Name,MainManifest,MainAB,MainData,MainTex\n127,0,1,Wedding Dress(Inner),abdata,chara/inner_wedding_dress.unity3d,p_o_top_inner06,cf_top_inner06_t\n";
        let entries = parse_csv_list(text, 0);
        assert_eq!(entries.len(), 1, "{entries:?}");
        assert_eq!(entries[0].category_no, 210);
        assert_eq!(entries[0].id, 127);
        assert_eq!(entries[0].main_data, "p_o_top_inner06");
        assert_eq!(entries[0].main_tex, "cf_top_inner06_t");
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn zipmod_csv_slot_508() {
        let path = crate::test_support::game_path(r"\mods\Sideloader Modpack\yamadamod\[yamadamod]nohairB rev8.zipmod");
        if !path.ok_exists() {
            return;
        }
        let cat = catalog_from_zipmod(&path);
        let e = cat.get(101, 508);
        assert!(e.is_some(), "keys={:?}", cat.by_id.keys().take(20).collect::<Vec<_>>());
        let e = e.unwrap();
        eprintln!("entry ab={} data={}", e.main_ab, e.main_data);
        let bytes = crate::mods::zipmod_bundle_named(&path, &e.main_ab).expect("bundle");
        let meshes = crate::unity::meshes_from_memory(bytes.to_vec());
        eprintln!("meshes={:?}", meshes.iter().map(|m| m.name.clone()).collect::<Vec<_>>());
        assert!(crate::unity::pick_maindata(&meshes, &e.main_data).is_some() || !meshes.is_empty());
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn zipmod_wedding_inner_slot_127() {
        let path = PathBuf::from(crate::test_support::game_path(r"\mods\Sideloader Modpack\Quokka\[Quokka]Inner Wedding Dress 1.0.zipmod"),
        );
        if !path.ok_exists() {
            return;
        }
        let cat = catalog_from_zipmod(&path);
        let e = cat
            .get_slot(210, 127, 100014396)
            .expect("wedding inner 210/127");
        assert_eq!(e.main_data, "p_o_top_inner06");
        let game = crate::test_support::game_path(r"");
        let (meshes, _) = crate::meshes_for_entry(&game, Some(&path), e);
        assert!(
            !meshes.is_empty(),
            "no meshes for {} / {}",
            e.main_ab,
            e.main_data
        );
        // ChaControl assigns create RTs after loading the mesh. A null
        // prefab MainTex is valid; test the actual catalog create recipe too.
        let (created,_)=crate::bake_clothes_create_textures(&game,e,[[1.0;4];4],&[],&[],&[]);
        let png=meshes.iter().find_map(|m|m.texture_png.as_ref()).or(created[0].as_ref())
            .expect("wedding inner needs static MainTex or a valid catalog create RT");
        let image=crate::teximg::load_from_memory(png).expect("clothing albedo must decode");
        assert!(image.width()>0 && image.height()>0);
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn dump_card_blocks() {
        use crate::card::{find_iend_end, lst_blocks, read_dotnet_string, read_i32_le, read_i64_le};
        use std::io::{Seek, SeekFrom};
        let card_path = crate::test_support::game_path(r"\UserData\chara\female\KK_091207.png");
        let data = crate::gamefs::read(&card_path).expect("read");
        let iend = find_iend_end(&data).expect("iend");
        let extra = &data[iend..];
        let mut cur = std::io::Cursor::new(extra);
        let _ = read_i32_le(&mut cur).unwrap();
        let marker = read_dotnet_string(&mut cur).unwrap();
        let version = read_dotnet_string(&mut cur).unwrap();
        let face_len = read_i32_le(&mut cur).unwrap();
        cur.seek(SeekFrom::Current(face_len as i64)).unwrap();
        let header_len = read_i32_le(&mut cur).unwrap() as usize;
        let pos = cur.position() as usize;
        let header_bytes = &extra[pos..pos + header_len];
        cur.set_position((pos + header_len) as u64);
        let header = rmpv::decode::read_value(&mut std::io::Cursor::new(header_bytes)).unwrap();
        let _total = read_i64_le(&mut cur).unwrap();
        let base = cur.position() as usize;
        let mut lines = vec![format!("marker={marker} version={version} header_len={header_len} base={base}")];
        for (name, bpos, bsize) in lst_blocks(&header) {
            let start = base + bpos as usize;
            let end = start + bsize as usize;
            let slice = &extra[start..end.min(extra.len())];
            let decoded = rmpv::decode::read_value(&mut std::io::Cursor::new(slice));
            let kind = match &decoded {
                Ok(v) if v.is_map() => format!("map n={}", v.as_map().map(|m| m.len()).unwrap_or(0)),
                Ok(v) if v.is_array() => format!("array n={}", v.as_array().map(|a| a.len()).unwrap_or(0)),
                Ok(v) => format!("other {v}"),
                Err(e) => format!("err {e}"),
            };
            let keys = if let Ok(v) = &decoded {
                if let Some(m) = v.as_map() {
                    m.iter()
                        .take(12)
                        .map(|(k, _)| k.as_str().unwrap_or("?").to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                } else {
                    String::new()
                }
            } else {
                String::new()
            };
            if name == "Custom" {
                match crate::card::read_msgpack(slice) {
                    Some(v) => {
                        let keys = v.as_map().map(|m| {
                            m.iter().map(|(k, val)| format!("{k}:{}", if val.is_map() {"map"} else if val.is_array() {"arr"} else {"v"})).collect::<Vec<_>>().join(",")
                        }).unwrap_or_default();
                        lines.push(format!("  custom_decoded map={} keys={keys}", v.is_map()));
                    }
                    None => lines.push("  custom_decoded=None".into()),
                }
            }
            let hex: String = slice.iter().take(24).map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ");
            lines.push(format!("block {name} pos={bpos} size={bsize} {kind} keys={keys} hex={hex}"));
            if name == "Coordinate" {
                if let Ok(v) = &decoded {
                    if let Some(arr) = v.as_array() {
                        if let Some(first) = arr.first() {
                            let inner = if first.is_map() {
                                Some(first.clone())
                            } else {
                                first.as_slice().and_then(crate::card::read_msgpack)
                            };
                            if let Some(slot) = inner {
                                let ck = slot.as_map().map(|m| {
                                    m.iter().map(|(k, val)| format!("{k}:{}", if val.is_map() {"map"} else if val.is_array() {"arr"} else {"v"})).collect::<Vec<_>>().join(",")
                                }).unwrap_or_default();
                                lines.push(format!("  coord0 keys={ck}"));
                                if let Some(m) = slot.as_map() {
                                    if let Some((_, arr)) = m.iter().find(|(k, _)| k.as_str() == Some("subPartsId")) {
                                        lines.push(format!("  subPartsId={}", arr.to_string().chars().take(200).collect::<String>()));
                                    }
                                }
                            } else {
                                lines.push(format!("  coord0 unwrap failed bin_len={}", first.as_slice().map(|s| s.len()).unwrap_or(0)));
                            }
                        }
                    }
                }
            }
        }
        std::fs::write(crate::test_support::project_path!("Saved/spike/card_blocks.txt"), lines.join("\n")).ok();
        eprintln!("{}", lines.join("\n"));
    }
}
