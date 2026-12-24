//! What each outfit of a card asks for and nothing provides: a zipmod without the item, or an id no list has. Her slot
//! then stays empty, and what is left can be a bald girl with nothing on (jeanne_alter's outfit 1 names eight items its
//! mod does not have). Read only: the card is not changed, and the outfit can still be worn.
use crate::card::CardInfo;
use crate::list::ChaListCatalog;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const CLOTHES_PART: [&str; 9] = ["top", "bottom", "bra", "shorts", "gloves", "pantyhose", "socks", "shoes_inner", "shoes_outer"];

/// The id the **original** writes into the card when it cannot resolve a GUID: the part comes off.
///
/// Read verbatim from KK's `UniversalAutoResolver.cs` (`F:\Koikatsu\Koikatsu1\Koikatu\kk_decomp`), both branches
/// of `ResolveStructure`: `:1040` (the stored id parses as a plain int, i.e. it is a vanilla row the card never
/// asked for) and `:1057` (no `ResolveInfo` at all) are each `item.Value.SetMethod(structure, 99999999);`.
/// So a card whose field holds it is a card the game itself stripped that slot on, and the original opening the
/// same card draws nothing there: `ChaControl.cs:7247` loads category 105 with the id, no list row has it, and the
/// `if ((bool)base.objClothes[kindNo])` at `:7258` leaves the slot destroyed (`:7214-7228` already released it).
///
/// **Therefore it is not a gap.** An outfit that "names an item nothing provides" has to name one; this names the
/// absence of one, and reporting it made 19 of the hundred crowd cards' 73 lacking outfits (one of them severe --
/// C031 outfit 5, `top` and `pantyhose` both stripped) a count of something the player cannot act on and we did
/// not get wrong.
///
/// **Known blind spot, by construction**: `:1034`/`:1051` write **1** instead, for a `PartsInfo` (an accessory)
/// in the maker with `Sideloader.KeepMissingAccessories` on. Id 1 is a real vanilla row, so such a slot is worn
/// as that row and is indistinguishable here from a card that asked for it. Not counted, not detectable.
pub(crate) const TAKEN_OFF: i32 = 99_999_999;

/// **Why** a part is not worn, in the words the player needs (`reader.gap_*` in the text tables). Only the first
/// four are the card's or the machine's business; `OurBug` is ours, and it is said as such.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum GapReason {
    /// Nothing has been worked out yet (a caller with no mods tree to ask).
    #[default]
    Unknown,
    /// The card names a mod and this machine does not have it. Installing it brings the part back.
    ModMissing,
    /// The mod is installed, but its own list has no such id -- usually a different version of the mod.
    ModNoId,
    /// The list row is there and **no installed archive, and no loose `abdata` file, carries its bundle**. The
    /// original is no better off: `Lists.cs` `LoadListInternal` keeps such a row (it gates only on
    /// `ListInfoBase::Set`, which always returns true, and on the id being free) and `ChaControl`'s
    /// `LoadCharaFbxDataNoAsync` then ends in `actObj(null)` -- nothing drawn. Only this case may tell the player
    /// that the original shows nothing either.
    ModLacksFile,
    /// The card stored a bare id and no installed mod declares it.
    NoSource,
    /// The row is there, its bundle is there, and the part still is not worn -- or a bare id that something does
    /// declare went unworn. Neither is the card's fault or the mod's: we failed to draw it.
    OurBug,
}

impl GapReason {
    /// The word the log carries and the text-table id it chooses (`reader.gap_*`). One spelling for both, so a
    /// reading of the log and what the player saw cannot drift apart.
    pub fn key(self) -> &'static str {
        match self {
            GapReason::Unknown => "unknown",
            GapReason::ModMissing => "mod_missing",
            GapReason::ModNoId => "mod_no_id",
            GapReason::ModLacksFile => "mod_lacks_file",
            GapReason::NoSource => "no_source",
            GapReason::OurBug => "our_bug",
        }
    }
    /// The `reader.gap_*` id, for the four the player is told about; `None` for `Unknown` and for `OurBug`, which
    /// is said in the log rather than blamed on the card.
    pub fn text_id(self) -> Option<&'static str> {
        match self {
            GapReason::ModMissing => Some("reader.gap_mod_missing"),
            GapReason::ModNoId => Some("reader.gap_mod_no_id"),
            GapReason::ModLacksFile => Some("reader.gap_mod_lacks_file"),
            GapReason::NoSource => Some("reader.gap_no_source"),
            GapReason::Unknown | GapReason::OurBug => None,
        }
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Gap {
    /// A slot of `CLOTHES_PART`, or "top_sub", "hair", "hair_accessory", "accessory".
    pub part: String,
    pub category: i32,
    pub id: i32,
    /// The mod the card names; empty: a plain id.
    pub guid: String,
    /// Why it is not worn (`classify_reasons`); `Unknown` until that has run.
    #[serde(default)]
    pub reason: GapReason,
}

/// Why a gap is one, answered by the mods index alone (`classify_reasons`, where the catalogue cannot say
/// without asking). An archive **on this machine** declares the slot and the part is still not drawn: ours
/// (`OurBug`). One declares it but is not here: the mod is missing. None declares it: a version difference for
/// a named mod, a bare number nobody answers otherwise. No index at all: still `Unknown`, never a guess.
///
/// A named mod is asked for by its own name: authors reuse each other's numbers, and `Jeanne_Alter_Cetol`'s 1.1.0 lacking
/// seven items of a card made for 1.2 was called our bug, because six other mods carry the same number (2026-12-24).
fn reason_from_index(mods: &Path, category: i32, id: i32, guid: &str) -> GapReason {
    let named = !guid.trim().is_empty();
    let Some(db) = crate::modsindex::for_tree(mods).or_else(crate::modsindex::active) else {
        return GapReason::Unknown;
    };
    match db.slot_archive(category, id, guid.trim()) {
        Some((_, rel)) => {
            // **Anchor `rel` on the folder the index was built from**, not on the `game` this was called with:
            // the reader's own open hands the *library* in there, so `mods` was `base_v1/mods` while the index had
            // been built from the installation's `mods/` -- and every installed mod read as "not on this machine"
            // (`here=false` on all seven of `RWBY - YangXiaoLong`'s gaps, 2026-12-21, caught by printing the
            // comparison instead of trusting the label).
            let here = std::path::Path::new(db.built_from()).join(&rel).is_file()
                || mods.join(&rel).is_file()
                || crate::oklib::active_dir().is_some_and(|lib| lib.join("mods").join(&rel).is_file());
            if std::env::var_os("OK_DIAG").is_some() {
                // `here` first: the path after it can hold CJK that a console code page cuts short.
                eprintln!("OKGAPINDEX here={here} cat={category} id={id} mods={} index_from={} rel={rel}",
                    mods.display(), db.built_from());
            }
            if here { GapReason::OurBug } else { GapReason::ModMissing }
        }
        None => if named { GapReason::ModNoId } else { GapReason::NoSource },
    }
}

/// Works out each gap's `reason` from the mods tree, with point queries only (an open never walks it).
///
/// The order matters and is the one the messages assume: a GUID that is not installed is the end of it (the
/// original reports a missing mod and wears nothing); then the mod's own list; then whether anything at all
/// carries the row's bundle; and only what survives all three is ours to answer for.
pub fn classify_reasons(game: &Path, gaps: &mut [Gap], mods_catalog: &ChaListCatalog,
    index: &HashMap<String, PathBuf>) {
    let mods = game.join("mods");
    let installed = |guid: &str| index.keys().any(|k| k.eq_ignore_ascii_case(guid.trim()));
    for g in gaps.iter_mut() {
        let named = !g.guid.trim().is_empty();
        // Whether a GUID is installed is answered by the index already in hand: no question reaches the catalogue.
        if named && !installed(&g.guid) { g.reason = GapReason::ModMissing; continue; }
        // **The rest of this needs the catalogue, and an OK card's catalogue only answers what was recorded.**
        // `get` would turn each missing part's id into a new question (`okLt cat <category> <id>`) -- and the ids
        // a gap diagnostic asks about are precisely the unrecorded ones, so every old OK card stopped opening
        // (2026-12-18: 8 of the 18 shipped cards, and the breeding child cards in the package's self-check).
        // Where the view cannot say without asking, the gap keeps `Unknown` and the player gets the plain
        // "this part is missing" line, exactly as before this diagnostic existed.
        //
        // Reverse-tested both halves (2026-12-18): with `get` and this `continue` both put back, `klara` fails
        // again with `okLt cat 101 990`. **The first attempt put back only `get` and the card stayed green** --
        // the `continue` alone already keeps the question away, so a reverse test of one half proves nothing.
        // An arm that asked anyway while recording (`None if !oklib::replaying() => get(...)`) was tried and
        // taken out again: a card converted with it was still one answer short of the shipped build's for the
        // same original card (`okLt cat 405 1801`), so it bought nothing and only widened what this diagnostic
        // may touch. That one extra question costs no part on screen -- both cards replay the same 47 part
        // names -- and where it comes from is still open (2026-12-18).
        let Some(row) = mods_catalog.row_at_hand(g.category, g.id) else {
            // **The catalogue cannot say without asking; the mods index can, as one point query.** An original
            // card's catalogue is deferred, so on the reader's own path every gap used to come out `unknown`
            // (2026-12-18: all 8 on `RWBY - YangXiaoLong`) and the player got the bare "this part is missing"
            // line. The index (`mods_index.db`, the installation's or the library's) is not the card's recorded
            // answers, so asking it adds no question to an OK card -- that is the rule this whole function is
            // built around. It changes only the sentence, never which parts are drawn.
            g.reason = reason_from_index(&mods, g.category, g.id, &g.guid);
            continue;
        };
        g.reason = if row.is_none() {
            // Nothing declares this id: either the card named a mod whose list does not have it (a version
            // difference) or it stored a bare number nobody answers.
            if named { GapReason::ModNoId } else { GapReason::NoSource }
        } else {
            // A row exists. Is its bundle anywhere on this machine?
            let bundle = row.map(|e| e.main_ab.trim().to_owned()).unwrap_or_default();
            let key = if bundle.starts_with("abdata/") { bundle.clone() } else { format!("abdata/{bundle}") };
            let carried = !bundle.is_empty()
                && (!crate::modsindex::bundle_archives(&mods, &key).is_empty()
                    || game.join(&key).is_file());
            if carried { GapReason::OurBug } else { GapReason::ModLacksFile }
        };
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct OutfitGaps {
    pub outfit: i32,
    /// She would show too much or lose her hair (`is_severe`).
    pub severe: bool,
    pub gaps: Vec<Gap>,
}

/// Nothing over her body (no top, and no bottom either asked for or found), or her hair gone.
pub fn is_severe(gaps: &[Gap], bottom_asked: bool) -> bool {
    let has = |part: &str| gaps.iter().any(|g| g.part == part);
    (has("top") && (has("bottom") || !bottom_asked)) || has("hair") || has("hair_accessory")
}

fn gap(part: &str, category: i32, id: i32, guid: &str) -> Gap {
    Gap { part: part.to_string(), category, id, guid: guid.to_string(), reason: GapReason::Unknown }
}

/// The same lookups the open makes for this outfit (`lists_stage`, the hair and accessory passes).
pub(crate) fn of_outfit(card: &CardInfo, outfit: i32, vanilla: &ChaListCatalog, mods: &ChaListCatalog,
    index: &HashMap<String, PathBuf>) -> Vec<Gap> {
    // Annotated: the shoes check below reads this list before anything is pushed into it.
    let mut gaps: Vec<Gap> = Vec::new();
    let slots = crate::select_card_clothes(card, outfit, vanilla, mods, index);
    for (kind, name) in crate::CLOTHES_PROP.iter().enumerate() {
        if slots.get(kind).is_some_and(Option::is_some) { continue; }
        let prop = format!("outfit{outfit}.ChaFileClothes.{name}");
        let resolve = card.resolves.iter().find(|r| r.property == prop);
        let id = card.clothes_ids.get(kind).copied().unwrap_or(0);
        // `TAKEN_OFF`: the card itself records this slot as stripped, so the original draws nothing there either.
        if resolve.is_none() && (id == 0 || id == TAKEN_OFF) { continue; }
        let category = if kind < 7 { 105 + kind as i32 } else { 112 };
        let (id, guid) = (resolve.map_or(id, |r| r.slot), resolve.map_or("", |r| r.mod_id.as_str()));
        // **KK has one shoes slot, not two.** `category` above is 112 for both kind 7 and kind 8, because the
        // original keeps inner and outer shoes in the same category and `shoesType` picks which one is worn
        // (2026-12-04, Docs/ERROR_LOG.md: "两个槽都是 cat 112" was read as two slots once already). So when both
        // halves name the same missing item, that is one missing item said twice: on the hundred crowd cards 24 of
        // the 27 shoe cases were an exact `(112, id, guid)` pair, and all 24 were counted twice. The outer half is
        // dropped only when the inner one is already in the list -- three outfits of C071 lack only the outer, and
        // those keep their row.
        let shoes_said = kind == 8
            && gaps.iter().any(|g| g.part == CLOTHES_PART[7] && g.category == category && g.id == id && g.guid == guid);
        if shoes_said { continue; }
        gaps.push(gap(CLOTHES_PART[kind], category, id, guid));
    }
    let top_type = slots.first().and_then(Option::as_ref).and_then(|(entry, _, _)| entry.info("Kind").parse().ok()).unwrap_or(0);
    if top_type == 1 || top_type == 2 {
        let subparts = crate::select_card_top_subparts(card, outfit, top_type, vanilla, mods, index);
        for (kind, sub) in subparts.iter().enumerate() {
            let id = card.sub_parts_id.get(kind).copied().unwrap_or(0);
            if sub.is_none() && id != 0 && id != TAKEN_OFF {
                gaps.push(gap("top_sub", (if top_type == 1 { 200 } else { 210 }) + kind as i32, id, ""));
            }
        }
    }
    let mut lists = HashMap::new();
    for (i, &id) in card.hair_ids.iter().enumerate() {
        if id == 0 || id == TAKEN_OFF { continue; }
        let category = 101 + i as i32;
        let resolve = card.resolves.iter().find(|r| r.names_card_id(id) && (101..=104).contains(&r.category_no));
        let guid = resolve.map_or("", |r| r.mod_id.as_str());
        let zip = resolve.and_then(|r| crate::guid_path(index, &r.mod_id));
        // **Asked with the resolve's slot, as the open itself asks** (`extract.rs`, `lookup_entry(.., resolve.slot,
        // resolve.local_slot)`). The card's block keeps the id it was saved with, and after a `Migrate` that is the
        // OLD mod's id: `enimaroah.TwilekHead:990 -> yamadamod.nohairB:500` asked nohairB for 990, found nothing and
        // printed "OUR BUG -- hair cat=101 id=990" on 22 opens of 2026-12-22 while the hair was drawn right (500 is
        // なし). Clothes above already take `r.slot`.
        let (slot, local) = resolve.map_or((id, id), |r| (r.slot, r.local_slot));
        if crate::lookup_entry(vanilla, &mut lists, zip.map(PathBuf::as_path), guid, category, slot, local).is_none() {
            gaps.push(gap("hair", category, slot, guid));
        }
    }
    let part = |slot: Option<usize>, name: &str| if slot.is_some_and(|s| card.hair_acc.contains_key(&(outfit, s as i32)))
        || name.to_ascii_lowercase().contains("hair") { "hair_accessory" } else { "accessory" };
    let want = crate::outfit_prefix(outfit);
    let mut resolved = HashSet::new();
    for r in &card.resolves {
        if !crate::is_mesh_category(r.category_no) || !crate::role_for_category(r.category_no, &r.property).starts_with("acc") { continue; }
        let property = r.property.to_ascii_lowercase();
        if property.contains("outfit") && !property.contains(&want) { continue; }
        let slot = crate::accessory_slot_from_property(&r.property);
        resolved.extend(slot);
        if crate::is_dummy_part("", Some(&r.name)) { continue; }
        let zip = crate::guid_path(index, &r.mod_id);
        if crate::lookup_entry(vanilla, &mut lists, zip.map(PathBuf::as_path), &r.mod_id, r.category_no, r.slot, r.local_slot).is_none() {
            gaps.push(gap(part(slot, &r.name), r.category_no, r.slot, &r.mod_id));
        }
    }
    for (slot, a) in card.accessory.iter().enumerate() {
        if a.type_id == 120 || a.id == TAKEN_OFF || !crate::is_mesh_category(a.type_id) || resolved.contains(&slot) { continue; }
        if !crate::role_for_category(a.type_id, "").starts_with("acc") { continue; }
        if vanilla.get(a.type_id, a.id).is_none() && mods.get(a.type_id, a.id).is_none() {
            gaps.push(gap(part(Some(slot), ""), a.type_id, a.id, ""));
        }
    }
    gaps
}

/// Slots the open asked for and got nothing back for. The gaps above ask the catalogue ("is there an entry for this
/// id?"); this asks the only question that matches what the user sees ("did the slot make anything?"). The two are not
/// the same: under a base library the catalogue answers out of `sources.okidx`, which still names archives the library
/// does not carry (`base_v1\mods\...` need not exist), so the lookup succeeds, the data cannot be read, and the part
/// silently is not there. kks_Saria lost 13 accessory slots -- her whole hairstyle -- with no line anywhere
/// (2026-11-18, Docs/OK_CARD_MISSING_PARTS_REPORTING.md).
///
/// This is level 1 of the two: the character opens, the part simply is not on her. Level 2 (what stops the open, e.g.
/// a missing `okLt` answer or body data) is okstrict.rs and fails loudly on its own.
static EMPTY_SLOTS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

/// Which card the rows belong to (`CardInfo::source_digest`); another card clears them.
static EMPTY_SLOTS_CARD: Mutex<u64> = Mutex::new(0);

/// **Every test that touches the two statics above takes this first, and holds it to the end.**
///
/// They are process-wide and the harness runs tests in parallel, so without it one test's `begin_card` (a new digest
/// clears) or `clear_empty_slots` empties the list another test is in the middle of asserting on. Measured 2026-12-16
/// by concentrating the five tests that share them (8 threads, 25 runs): `a_later_arrival…` red 13, the ME shader gate
/// 12, `an_id_that_only_another_category…` 2, `catalog_textures`'s `an_absent_archive…` 2 -- while the whole suite ran
/// 3/3 green, because among 785 tests those five rarely land together. **A flake nobody can reproduce is a flake
/// nobody has to fix**, so the reproducer is the five-test filter, not the suite.
///
/// Clearing immediately before the call you assert on (what `catalog_textures` did in 2026-12-05 for its own flake)
/// stops your own rows going missing and **still wipes everybody else's**; it is why that file is one of the clearers
/// above. The store is deliberately **not** thread-local: the open's pushes happen on rayon's workers, and rows that
/// stayed on those threads would be invisible to the reader -- changing the product to suit the tests.
///
/// Poisoning is swallowed as everywhere else here: a failing test panics holding the guard, and the tests after it
/// must still run, or one real failure turns into a string of fake ones.
#[cfg(test)]
pub(crate) fn test_gate() -> std::sync::MutexGuard<'static, ()> {
    static GATE: Mutex<()> = Mutex::new(());
    GATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Starts (or continues) collecting for one card. Every outfit and garment state of the same card adds to one list;
/// a different card starts over.
pub(crate) fn begin_card(digest: u64) {
    let mut current = EMPTY_SLOTS_CARD.lock().unwrap_or_else(|e| e.into_inner());
    if *current == digest { return; }
    *current = digest;
    EMPTY_SLOTS.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// The two passes that report the same gap under one key: the catalogue pass (`log`, from `of_outfit`, which knows
/// only that the slot resolved to `None`) and the push pass (`report_empty_slot`, which carries a `why`). Which one
/// owns the row is **whichever arrives first**, so 2026-12-11's "216 rows with a `why`, 437 without" was never two
/// causes -- it was two emitters. The overlap (how many gaps BOTH passes see) decides the cheap fix: large overlap
/// means "prefer the row that has a reason" suffices; small means the reason has to be plumbed out of the selection
/// path. It is only measurable from the suppressed second arrival, so this says it under `OK_DIAG=1`.
fn gap_seen_again(pass: &str, key: &str) {
    if std::env::var_os("OK_DIAG").is_none() { return; }
    eprintln!("ok-extract: gap seen again pass={pass} key={key}");
}

/// Keeps one row per slot; false when that slot has already been reported, by either pass.
///
/// **A later arrival that carries a reason replaces a stored row that has none** -- still one row per slot, still
/// said once, but the row the player is shown (`empty_slots`) is the one that says why. Measured 2026-12-11 on the
/// 47 KK cards that open: 653 gaps, of which the catalogue pass owned 437 because it arrived first -- and the push
/// pass, which has the `why`, reached **235** of those later. Preferring the reason lifts the rows that say why from
/// 216 to 451 without plumbing anything out of the selection path; the 202 that only the catalogue pass ever sees
/// are the residue, and the measured cost basis for doing that plumbing.
fn remember(key: String, row: String) -> bool {
    let mut seen = EMPTY_SLOTS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, stored)) = seen.iter_mut().find(|(k, _)| *k == key) {
        if row.contains(" why=") && !stored.contains(" why=") { *stored = row; }
        return false;
    }
    seen.push((key, row));
    true
}

/// Reports one such slot, once per (part, category, id, guid) however it was found. `why` says what could not be had,
/// `source` the archive or file the entry named (empty when it named none). The catalogue pass (`log`) registers the
/// same keys, so a slot both passes notice is said once, not twice.
pub(crate) fn report_empty_slot(outfit: i32, part: &str, category: i32, id: i32, guid: &str, source: &str, why: &str) {
    let row = format!("pass=push part={part} cat={category} id={id} guid={guid} source={source} why={why}");
    let key = format!("{part}|{category}|{id}|{guid}");
    if !remember(key.clone(), row.clone()) { gap_seen_again("push", &key); return; }
    let line = format!("ok-extract: outfit {outfit} item missing {row}");
    eprintln!("{line}");
    crate::ffi::ffi_log(0, &line);
}

/// A card names a mod item whose GUID no installed archive declares, and the open wears the vanilla item that has the
/// same id instead (`lookup_entry`, as Sideloader does with an unresolved id). It looks like a normal outfit and is
/// someone else's clothes: C065's micro skirt came out as the vanilla pleated skirt A, and nothing said so (2026-12-02).
/// Said once per (category, id, guid), next to the empty slots: `OK_SILENT_STAND_IN=1` keeps it quiet (reverse test).
pub(crate) fn report_vanilla_stand_in(category: i32, id: i32, guid: &str, vanilla: &str) {
    static QUIET: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *QUIET.get_or_init(|| std::env::var("OK_SILENT_STAND_IN").as_deref() == Ok("1")) { return; }
    let row = format!("part=stand-in cat={category} id={id} guid={guid} source=vanilla:{vanilla} why=mod not installed, the vanilla item of the same id is worn instead");
    if !remember(format!("stand-in|{category}|{id}|{guid}"), row.clone()) { return; }
    let line = format!("ok-extract: vanilla stand-in {row}");
    eprintln!("{line}");
    crate::ffi::ffi_log(0, &line);
}

/// A card names a mod item whose GUID no installed archive declares, and the id it stored is a plain vanilla item
/// of that category -- so the original takes the part off (`SetMethod(structure, 99999999)`) and the slot falls
/// back to its default id: nothing for a clothing slot, the hairstyle 0 for hair, nothing for an accessory. Said
/// through the same channel as the empty slots, because for the player this **is** a missing mod: it is the one
/// row that tells them why the garment is not there. `OK_SILENT_STAND_IN=1` keeps it quiet (reverse test).
pub(crate) fn report_missing_mod_part(category: i32, id: i32, guid: &str, vanilla: &str) {
    static QUIET: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *QUIET.get_or_init(|| std::env::var("OK_SILENT_STAND_IN").as_deref() == Ok("1")) { return; }
    let row = format!("part=missing-mod cat={category} id={id} guid={guid} source=vanilla:{vanilla} \
        why=mod not installed and the id is a plain vanilla item, so the part comes off (as the game does)");
    if !remember(format!("missing-mod|{category}|{id}|{guid}"), row.clone()) { return; }
    let line = format!("ok-extract: missing mod part {row}");
    eprintln!("{line}");
    crate::ffi::ffi_log(0, &line);
}

/// A card names a mod this installation lacks for a texture id, and **no row of that id exists at all** -- so the
/// original writes 99999999 just the same (`UniversalAutoResolver.cs:1057`, KK, the branch before the vanilla-shape
/// test) and draws nothing.
///
/// Separate from `report_missing_mod_part` because that row's reason, "the id is a plain vanilla item", is only true
/// when such a row exists. Of the 63 absent-archive 4xx resolves on the twelve KK cards **61 have no row anywhere**,
/// and reporting those through the other function printed `source=vanilla:` empty next to a reason that did not hold
/// -- a false reason in the one line the player gets (2026-12-05). `OK_SILENT_STAND_IN=1` keeps it quiet.
pub(crate) fn report_missing_mod_texture(category: i32, id: i32, guid: &str) {
    static QUIET: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *QUIET.get_or_init(|| std::env::var("OK_SILENT_STAND_IN").as_deref() == Ok("1")) { return; }
    let row = format!("part=missing-mod-texture cat={category} id={id} guid={guid} source= \
        why=mod not installed and no item of this category has that id, so nothing is drawn (as the game does)");
    if !remember(format!("missing-mod-texture|{category}|{id}|{guid}"), row.clone()) { return; }
    let line = format!("ok-extract: missing mod texture {row}");
    eprintln!("{line}");
    crate::ffi::ffi_log(0, &line);
}

/// **The ME shader gate is empty, and the player's own list says so.** `me_shader_registration`
/// accepts any shader name when no MaterialEditor registration list resolves. An empty gate and a
/// working gate look the same from outside, which is the shape `79b437ae4` already cost us once, so
/// the one line the player gets has to say which it is.
///
/// How often that arm is taken was **wrong here for a day**: this said the base library holds
/// neither generation's list, so an OK card opened with no game takes it -- the shipping path. The
/// measurement refutes it: on the 101 OK cards (`X:/NoGame` + the base library) **84 resolve a list**
/// and this function fires **0 times**; the other 17 ask nothing. The xml is neither on the library's
/// disk nor in its index, so the **card's own pack** serves it -- the conversion read it and recorded
/// it. So this is the arm for a card converted on a machine that had no decomp tree, which is a
/// per-card property, and the row still has to exist: that card's gate really is empty.
///
/// Keyed by shader, and `remember`'s store is cleared per card, so this is once per card per
/// shader -- not once per process, which would print for the first card and then look exactly
/// like "nothing else to report". `OK_SILENT_STAND_IN=1` keeps it quiet.
pub(crate) fn report_me_shader_list_unavailable(shader: &str) {
    static QUIET: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *QUIET.get_or_init(|| std::env::var("OK_SILENT_STAND_IN").as_deref() == Ok("1")) { return; }
    let row = format!("part=me-shader-list cat=0 id=0 guid= source= \
        why=this generation's MaterialEditor registration list is not available, so the card's \
        shader switch to {shader} was accepted without checking it");
    if !remember(format!("me-shader-list|{}", shader.to_ascii_lowercase()), row.clone()) { return; }
    let line = format!("ok-extract: me shader list unavailable {row}");
    eprintln!("{line}");
    crate::ffi::ffi_log(0, &line);
}

/// The list holds no row of **this** category with that id, and the only row of that id anywhere belongs to another
/// category -- so it is not the item, it is a number collision, and it is never worn.
///
/// `ChaListCatalog::get_slot` answers across categories on purpose (an OK card's recorded `okLt cat-slot` answers and a
/// zipmod's own list need it), and the two accessory callers already dropped such an answer (`e.category_no == cat`),
/// but the prefetch pass did not: a KK card asking for head-side accessory `cat 123 id 216` from a mod it lacks got
/// **top id 216, the china dress**, and 8 `cf_o_top_china_*` / `cf_o_bot_china_*` meshes with 148-byte (blank)
/// textures were loaded and drawn on 9 of the 12 KK cards while the original drew nothing (B 線 2026-12-04). The same
/// collision put C041's jacket on the feet as a seal head accessory (2026-11-29). Refused in `lookup_entry` now, so
/// no caller has to remember. `OK_SILENT_STAND_IN=1` keeps it quiet (reverse test).
///
/// **It is our table's property, not the card's defect, and the row now says so.** The original queries
/// `(category, id)`: `ChaListControl.GetListInfo` (KK `ChaListControl.cs:41-53`) indexes
/// `Dictionary<CategoryNo, Dictionary<int, ListInfoBase>>` (`:9`) and returns null when either level misses,
/// and all 13 `GetListInfo(` call sites in `ChaControl.cs` check that null -- so **a cross-category answer cannot
/// reach the game at all**; the concept exists only because we fold the catalogue into one flat table. Measured
/// 2026-12-11: **46 rows over 37 of the 47 KK cards that open**, so this line is the most-printed of the gap
/// family -- and the card-facing "which mods am I missing" list must not read it as 46 defects. The row keeps the
/// `part=other-category` tag so such a list can place it below the real missing-GUID rows.
pub(crate) fn report_cross_category(asked_category: i32, asked_id: i32, guid: &str, found_category: i32, found: &str) {
    static QUIET: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *QUIET.get_or_init(|| std::env::var("OK_SILENT_STAND_IN").as_deref() == Ok("1")) { return; }
    let row = format!("part=other-category cat={asked_category} id={asked_id} guid={guid} \
        source=cat{found_category}:{found} why=a number collision in OUR catalogue, not a gap in the card: \
        one flat table answers across categories, while the game asks per category and never sees this row. \
        Nothing is worn, and the original wears nothing either");
    if !remember(format!("other-category|{asked_category}|{asked_id}|{guid}"), row.clone()) { return; }
    let line = format!("ok-extract: other category {row}");
    eprintln!("{line}");
    crate::ffi::ffi_log(0, &line);
}

/// Every slot reported, by either pass (the conversion prints them; they do not fail it).
pub fn empty_slots() -> Vec<String> { EMPTY_SLOTS.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|(_, r)| r.clone()).collect() }
/// Clears them (one conversion's rows must not be another card's).
pub fn clear_empty_slots() { EMPTY_SLOTS.lock().unwrap_or_else(|e| e.into_inner()).clear(); *EMPTY_SLOTS_CARD.lock().unwrap_or_else(|e| e.into_inner()) = 0; }

/// What the last open said its outfit lacks (tests).
#[cfg(test)]
static OPENING: Mutex<Option<Vec<Gap>>> = Mutex::new(None);

/// One line per gap: what `lookup_entry` says for an item a zipmod lacks, for all the ways a slot stays empty. To stderr
/// and to the game's log, which stderr does not reach.
pub(crate) fn log(card: &str, outfit: i32, gaps: &[Gap]) {
    #[cfg(test)]
    if card == "opening" { *OPENING.lock().unwrap_or_else(|e| e.into_inner()) = Some(gaps.to_vec()); }
    for g in gaps {
        // `pass=catalogue`: this pass knows the slot resolved to `None`. `reason=` says why, when
        // `classify_reasons` has run (a caller with no mods tree leaves it `unknown`). The text head stays
        // `item missing`, so every existing grep and reading still matches -- a prose variant would have made a
        // second spelling of the same thing instead.
        let row = format!("pass=catalogue part={} cat={} id={} guid={} reason={}",
            g.part, g.category, g.id, g.guid, g.reason.key());
        // **Ours, and said so.** The row is in a mod's list, the bundle it names is on this machine, and the part
        // still is not worn -- or a bare id that something does declare went unworn. No card and no mod can cause
        // that combination, so it is never reported as a missing mod.
        if g.reason == GapReason::OurBug {
            let line = format!("ok-extract: OUR BUG -- {} cat={} id={} guid={} has its list row and its bundle on \
                this machine and still was not worn. The player is not missing a mod; we failed to draw it.",
                g.part, g.category, g.id, g.guid);
            eprintln!("{line}");
            crate::ffi::ffi_log(1, &line);
        }
        // Registered under the same key as `report_empty_slot`: the extraction meets the same slot again and would
        // otherwise say it a second time, in a second wording.
        let key = format!("{}|{}|{}|{}", g.part, g.category, g.id, g.guid);
        if !remember(key.clone(), row.clone()) { gap_seen_again("catalogue", &key); continue; }
        let line = format!("ok-extract: card {card} outfit {outfit} item missing {row}");
        eprintln!("{line}");
        crate::ffi::ffi_log(0, &line);
    }
}

/// The lists a card's items are looked up in. `original`: as an original card's open merges them, the archives she names
/// first and then the shared mods of its narrow view (extract_session_from_info).
fn mod_lists(mods_dir: &Path, index: &HashMap<String, PathBuf>, original: bool) -> std::sync::Arc<ChaListCatalog> {
    if !original { return crate::list::load_mods_catalog_shared(mods_dir); }
    let mut zips: Vec<_> = index.values().cloned().collect();
    zips.sort();
    zips.dedup();
    crate::list::card_mods_catalog(mods_dir, &zips)
}

/// Every outfit of a card, opened as the reader opens it: an OK card over its own pack, an original card over its game's
/// base library and its zipmods, a card under a game folder with no library with that folder's mods.
/// An original card used to be asked of the installation itself: it read all ~7300 archives, looked a Koikatsu 1 card's
/// items up in Sunshine's lists, took any mod's item of the same bare id for hers, and an open beside it on another
/// thread hid archives from it (2026-12-23, the 1-on-1's clothes tab).
pub fn scan(game: &Path, card: &Path) -> Result<Vec<OutfitGaps>, String> {
    if let Some(found) = crate::oklib::as_original_open(game, card, |lib| outfits_in(lib, card, true)) { return found; }
    let root = crate::oklib::root_for_card(game, Some(card));
    let held = crate::oklib::hold_library(&root)?;
    let library = held.is_some();
    if library && !crate::oklib::is_library_card(card) { return Ok(Vec::new()); }
    let _pack = if library { crate::oklib::mount_card_pack(card)? } else { None };
    outfits_in(&root, card, false)
}
fn outfits_in(root: &Path, card: &Path, original: bool) -> Result<Vec<OutfitGaps>, String> {
    let bytes = crate::card::card_file_bytes(card).map_err(|e| format!("{}: {e}", card.display()))?;
    let vanilla = crate::list::load_characustom_dir_shared(&root.join("abdata/list/characustom"));
    let mods_dir = root.join("mods");
    let mut outfits = Vec::new();
    for outfit in 0..7 {
        let Ok(mut info) = crate::card::parse_card_bytes_mode(&bytes, outfit, false) else { break };
        // The open drops what a StripAll migration removes before it asks which archives hold the card's GUIDs
        // (extract_session_from_info): asked with those GUIDs too, an OK card has no answer and every mod item reads as
        // missing (拾光.png: kks.co_bra_00 in outfit 3).
        crate::mods::apply_strip_all_migrations(root, &mut info);
        // As the open does: an id without a GUID is what the card's record (or the installation) says it is.
        crate::mods::apply_compatibility_resolve(root, &mut info);
        let wanted: HashSet<String> = info.resolves.iter().map(|r| r.mod_id.clone()).collect();
        let index = if wanted.is_empty() { HashMap::new() } else { crate::mods::find_guids(&mods_dir, Some(&wanted)) };
        let mods = mod_lists(&mods_dir, &index, original);
        let gaps = of_outfit(&info, outfit, &vanilla, &mods, &index);
        log(&card.display().to_string(), outfit, &gaps);
        let prop = format!("outfit{outfit}.ChaFileClothes.{}", crate::CLOTHES_PROP[1]);
        let bottom_asked = info.clothes_ids.get(1).is_some_and(|id| *id != 0) || info.resolves.iter().any(|r| r.property == prop);
        outfits.push(OutfitGaps { outfit, severe: is_severe(&gaps, bottom_asked), gaps });
    }
    Ok(outfits)
}

/// The hairstyle slots (categories 101..104) a card asks for and nothing provides. Breeding asks it of each parent:
/// the hair gene must not come from a parent whose own hairstyle cannot be shown, or the child is bald (crowd_C011
/// names a back hair his card has no entry for, 2026-11-23). Read only, and nothing is reported: these are the
/// parent's gaps, not the child's. Hair is in the `Custom` block, the same for every outfit, so outfit 0 answers it.
/// An original card under a base library (whose zipmods this cannot see) reports none, as `scan` does.
pub fn hairstyle_gaps(game: &Path, card: &Path) -> Result<Vec<Gap>, String> {
    let root = crate::oklib::root_for_card(game, Some(card));
    let held = crate::oklib::hold_library(&root)?;
    let library = held.is_some();
    if library && !crate::oklib::is_library_card(card) { return Ok(Vec::new()); }
    let _pack = if library { crate::oklib::mount_card_pack(card)? } else { None };
    let bytes = crate::card::card_file_bytes(card).map_err(|e| format!("{}: {e}", card.display()))?;
    let vanilla = crate::list::load_characustom_dir_shared(&root.join("abdata/list/characustom"));
    let mods_dir = root.join("mods");
    let mods = crate::list::load_mods_catalog_shared(&mods_dir);
    let mut info = crate::card::parse_card_bytes_mode(&bytes, 0, false).map_err(|e| format!("{}: {e}", card.display()))?;
    crate::mods::apply_strip_all_migrations(&root, &mut info);
    let wanted: HashSet<String> = info.resolves.iter().map(|r| r.mod_id.clone()).collect();
    let index = if wanted.is_empty() { HashMap::new() } else { crate::mods::find_guids(&mods_dir, Some(&wanted)) };
    let mut gaps = of_outfit(&info, 0, &vanilla, &mods, &index);
    gaps.retain(|g| g.part == "hair");
    Ok(gaps)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn gaps(parts: &[&str]) -> Vec<Gap> { parts.iter().map(|p| gap(p, 0, 1, "")).collect() }

    /// The cards of OK_RULE_CARDS (a file of paths), at most `most`.
    fn listed(most: usize) -> Vec<PathBuf> {
        let list = std::fs::read_to_string(std::env::var("OK_RULE_CARDS").expect("OK_RULE_CARDS")).unwrap();
        if std::env::var_os("OK_BASE_LIBRARY").is_none() { std::env::set_var("OK_BASE_LIBRARY", crate::repo_root().join("Content/IndependentResources/base_v1")); }
        list.lines().map(|l| l.trim_start_matches('\u{feff}').trim()).filter(|l| !l.is_empty()).take(most).map(PathBuf::from).collect()
    }
    fn items(gaps: &[Gap]) -> Vec<String> {
        let mut v: Vec<_> = gaps.iter().map(|g| format!("{} {} {} {}", g.part, g.category, g.id, g.guid)).collect();
        v.sort();
        v
    }
    fn said(r: &Result<Vec<OutfitGaps>, String>) -> String { serde_json::to_string(r).unwrap() }
    /// What a card's outfits lack is what opening that outfit says it lacks (one outfit of each card, a different one
    /// from card to card), and nothing walks the installation's `mods/`.
    ///   cargo test --release --lib -- --ignored --nocapture gaps_are_the_opens
    #[test]
    #[ignore = "reads the installation (OK_TEST_GAME_ROOT) and the cards listed in OK_RULE_CARDS"]
    fn gaps_are_the_opens_own() {
        use std::sync::atomic::Ordering::Relaxed;
        let game = crate::test_support::game();
        let cards = listed(usize::MAX);
        crate::modsindex::prepare_installation(&game.join("mods"), false).expect("the installation's index");
        let (mut walks, mut other, mut lacking, mut compared, mut ms) = (0, Vec::new(), 0, 0, 0u128);
        for (n, card) in cards.iter().enumerate() {
            let (before, t) = (crate::mods::INSTALLATION_WALKS.load(Relaxed), std::time::Instant::now());
            let found = scan(&game, card).unwrap_or_else(|e| panic!("{}: {e}", card.display()));
            ms += t.elapsed().as_millis();
            walks += crate::mods::INSTALLATION_WALKS.load(Relaxed) - before;
            let Some(one) = (!found.is_empty()).then(|| &found[n % found.len()]) else { continue };
            *OPENING.lock().unwrap() = None;
            let opened = crate::oklib::open_original_card(&game, card, one.outfit);
            let Some(Ok(_)) = opened else { println!("GAPS not opened {} outfit {}", card.display(), one.outfit); continue };
            let Some(open) = OPENING.lock().unwrap().take() else { continue };
            compared += 1;
            lacking += !open.is_empty() as usize;
            let (a, b) = (items(&one.gaps), items(&open));
            if a != b { println!("GAPS {} outfit {}\n  scan {a:?}\n  open {b:?}", card.display(), one.outfit); other.push(card.clone()); }
        }
        println!("\nGAPS cards={} compared={compared} lacking={lacking} different={} walks={walks} mean_ms={}", cards.len(), other.len(), ms / cards.len().max(1) as u128);
        assert!(compared > 0 && lacking > 0);
        assert_eq!(walks, 0);
        assert!(other.is_empty(), "{other:#?}");
    }
    /// An original card opening on another thread does not decide what this one lacks. Reverse: `scan` without
    /// `as_original_open`.
    #[test]
    #[ignore = "sets the process-wide narrow view (a stand-in original open), needs OK_RULE_CARDS and the installation: run alone"]
    fn gaps_ignore_another_original_card_opening_beside_them() {
        let game = crate::test_support::game();
        let cards = listed(12);
        let alone: Vec<String> = cards.iter().map(|c| said(&scan(&game, c))).collect();
        let install = crate::repo_root().join("Saved/Tests/GapsBesideAnOpen");
        std::fs::create_dir_all(install.join("mods")).unwrap();
        let (g, cs) = (game.clone(), cards.clone());
        let beside = crate::oklib::beside_a_stand_in_original_open(&install, std::time::Duration::from_secs(20),
            move || cs.iter().map(|c| said(&scan(&g, c))).collect::<Vec<_>>());
        let differ = alone.iter().zip(&beside).filter(|(a, b)| a != b).count();
        println!("\nGAPSBESIDE cards={} differ={differ}", cards.len());
        assert!(!cards.is_empty());
        assert_eq!(differ, 0);
    }

    /// **A slot the card itself records as stripped is not a gap, and one pair of shoes is one item.**
    ///
    /// Both halves inflated a published number: on the hundred crowd cards 19 of the 73 lacking outfits were
    /// nothing but `TAKEN_OFF` slots (one of them severe) and 24 of the 27 shoe cases were the same `(112, id,
    /// guid)` counted as `shoes_inner` and again as `shoes_outer`.
    #[test]
    fn a_stripped_slot_is_no_gap_and_a_pair_of_shoes_is_one_item() {
        let (vanilla, mods, index) = (ChaListCatalog::default(), ChaListCatalog::default(), HashMap::new());
        let with = |ids: Vec<i32>| {
            let card = CardInfo { clothes_ids: ids, ..Default::default() };
            of_outfit(&card, 0, &vanilla, &mods, &index)
        };
        // The liveness of this fixture: an ordinary missing id *is* a gap, so an empty answer below means the
        // rule fired and not that `of_outfit` reports nothing with empty catalogues.
        let one = with(vec![7, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(one.len(), 1, "an id no catalogue has must still be a gap: {one:?}");
        assert!(with(vec![TAKEN_OFF; 9]).is_empty(),
            "every slot stripped by the original is no gap at all: {:?}", with(vec![TAKEN_OFF; 9]));
        // Shoes: the same item in both halves is one gap, a different one in each is two, and the outer half
        // alone keeps its own row (three outfits of C071 are exactly that).
        let pair = with(vec![0, 0, 0, 0, 0, 0, 0, 42, 42]);
        assert_eq!(pair.len(), 1, "one pair of shoes, one missing item: {pair:?}");
        assert_eq!(pair[0].part, "shoes_inner", "the half that is kept is the one asked first: {pair:?}");
        assert_eq!(with(vec![0, 0, 0, 0, 0, 0, 0, 42, 43]).len(), 2, "two different shoes are two items");
        let outer = with(vec![0, 0, 0, 0, 0, 0, 0, 0, 42]);
        assert_eq!(outer.len(), 1, "the outer half alone is still a gap: {outer:?}");
        assert_eq!(outer[0].part, "shoes_outer", "{outer:?}");
    }
    /// **A migrated hair slot is asked with the slot the migration moved it to**, as the open asks it. The card's
    /// block keeps the old mod's id (990); asking the new mod for 990 found nothing and reported "OUR BUG -- hair"
    /// on 22 opens of the 2026-12-22 run (拾光, 克拉拉, 洛天依...) whose hair was drawn right. Reverse: ask with `id`.
    #[test]
    fn a_migrated_hair_slot_is_no_gap() {
        let _gate = test_gate();
        let mut vanilla = ChaListCatalog::default();
        // Not a plain vanilla bundle name, so the lookup wears it (`id_is_a_vanilla_coincidence` is false).
        vanilla.by_id.insert((101, 500), crate::list::ListEntry { category_no: 101, id: 500, name: "なし".into(),
            main_ab: "chara/etc.unity3d".into(), ..Default::default() });
        let resolve = crate::card::ResolveInfo { mod_id: "yamadamod.nohairB".into(), name: "nohairB".into(),
            property: "ChaFileHair.HairBack".into(), slot: 500, local_slot: 100029432, category_no: 101,
            migrated_from: Some("enimaroah.TwilekHead".into()), slot_before_migration: Some(990), by_number: false };
        let card = CardInfo { hair_ids: [990, 0, 0, 0], resolves: vec![resolve], ..Default::default() };
        begin_card(0x5eed_0990);
        let found = of_outfit(&card, 0, &vanilla, &ChaListCatalog::default(), &HashMap::new());
        assert!(found.iter().all(|g| g.part != "hair"), "the migrated hair is worn, not a gap: {found:?}");
        // Liveness: the same card with the slot unmigrated (990 nowhere) is a hair gap, so the pass did run.
        let mut plain = card.clone();
        plain.resolves[0].slot = 990;
        plain.resolves[0].slot_before_migration = None;
        let missing = of_outfit(&plain, 0, &vanilla, &ChaListCatalog::default(), &HashMap::new());
        assert!(missing.iter().any(|g| g.part == "hair" && g.id == 990), "an id nothing has is still a gap: {missing:?}");
        clear_empty_slots();
    }

    /// C065: a skirt GUID that no archive declares fell back to vanilla skirt 5 and nothing said so. The stand-in is
    /// reported (once, of the asked category only); a plain id without a GUID is not. Reverse: `OK_SILENT_STAND_IN=1`.
    #[test]
    fn vanilla_stand_in_for_an_uninstalled_guid_is_reported() {
        let _gate = test_gate();
        let mut vanilla = ChaListCatalog::default();
        for (cat, name) in [(106, "pleated skirt A"), (122, "seal")] {
            vanilla.by_id.insert((cat, 5), crate::list::ListEntry { category_no: cat, id: 5, name: name.into(), ..Default::default() });
        }
        let mut lists = HashMap::new();
        begin_card(0x5eed_c065);
        let worn = crate::lookup_entry(&vanilla, &mut lists, None, "n3x7xp.bottom&pantiesg02", 106, 5, 0);
        assert_eq!(worn.map(|e| e.name), Some("pleated skirt A".to_string()), "the vanilla item is still worn");
        crate::lookup_entry(&vanilla, &mut lists, None, "n3x7xp.bottom&pantiesg02", 106, 5, 0);
        crate::lookup_entry(&vanilla, &mut lists, None, "", 106, 5, 0);
        let rows: Vec<String> = empty_slots().into_iter().filter(|r| r.contains("part=stand-in")).collect();
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert!(rows[0].contains("cat=106 id=5 guid=n3x7xp.bottom&pantiesg02 source=vanilla:pleated skirt A"), "{}", rows[0]);
        clear_empty_slots();
    }

    /// **The empty ME shader gate is in the report the player gets, and the wiring is asserted too.**
    /// `me_shader_registration` accepts any shader name when no MaterialEditor registration list
    /// resolves. An empty gate and a working gate look the same from outside -- the shape `79b437ae4`
    /// already cost once. (This doc claimed that arm is the shipping path; measured, it is not --
    /// 84 of the 101 OK cards resolve a list out of their own pack and this reporter fires 0 times.
    /// It is the arm for a card converted where no decomp tree was, and the row still has to exist.)
    ///
    /// The end-to-end (open an OK card with no game and read `ok-extract`'s stderr) is **not** run
    /// here; it is written as a bounded residual risk in the test body below. What is asserted is
    /// the part this tree can assert: the row reaches `empty_slots`, which is what the card's
    /// `missing=` field and the reader's log read, so the reader side can observe it.
    #[test]
    fn the_me_shader_list_being_unavailable_reaches_the_report_the_player_sees() {
        let _gate = test_gate();
        begin_card(0x5eed_5ade);
        clear_empty_slots();
        let rows = || -> Vec<String> { empty_slots().into_iter().filter(|r| r.contains("part=me-shader-list")).collect() };
        // Reverse arm first, so a row left over from elsewhere cannot pass for this one.
        assert!(rows().is_empty(), "nothing reported yet: {:?}", rows());

        report_me_shader_list_unavailable("xukmi/EyeWPlus");
        let after = rows();
        assert_eq!(after.len(), 1, "one row per shader: {after:?}");
        assert!(after[0].contains("xukmi/EyeWPlus"), "the row names the shader that was accepted unchecked: {}", after[0]);
        assert!(after[0].contains("was accepted without checking"), "and says the gate was empty, not that a mod is missing: {}", after[0]);

        // Said once per shader, and a different shader is its own row: the key is the shader, and
        // `remember`'s store is cleared per card, so this is once per card -- not once per process,
        // which would print for the first card and then look exactly like "nothing more to report".
        report_me_shader_list_unavailable("xukmi/EyeWPlus");
        report_me_shader_list_unavailable("Az/StandardAlphaAlt");
        assert_eq!(rows().len(), 2, "deduped by shader, not collapsed to one: {:?}", rows());
        begin_card(0x5eed_5adf);
        assert!(rows().is_empty(), "a new card starts with an empty report: {:?}", rows());
        clear_empty_slots();

        // **Residual risk, bounded.** To reach the call site itself three things must hold at once:
        // no MaterialEditor registration list resolves, the card carries a ME shader override, and
        // the host surfaces `ffi_log`/stderr.
        //
        // The first was written here as "the shipping path"; **measured, it is the opposite** --
        // over the 101 OK cards (`X:/NoGame` + base library, which is the shipping path) **84
        // resolve a list** out of the card's own pack (`names=41 from=<lib>\kks_decomp\…`), and
        // `why=no-list` prints **0 times**. The xml is neither on the library's disk nor in its
        // `sources.okidx`, so what carries it is the card: the list is a **per-card** property, and
        // this arm belongs to a card converted on a machine with no decomp tree. So the risk is not
        // "the arm is unreachable" and not "the gate misses the shipping path" either -- it is that
        // **this gate does not cover the reaching, on a population we have not got**. The scan
        // below covers the one link that could silently disappear: the call itself.
        //
        // (And the 84 answer with KKS's 41 entries. A **KK** card opened against this library would
        // be answered by those same 41 rather than KK's own 23 -- `GENERATION_SPLIT_PATHS.md` §4's
        // coupling, now measured on the shipping path, not inferred.)
        let src = std::fs::read_to_string("src/accessories.rs").expect("the scan must read its own source, else its silence means nothing");
        let anchor = src.find(r#"me_shader_why("no-list")"#)
            .expect("unresolvable: the no-list exit was renamed, so this scan cannot say whether it still reports -- widen it or look by hand");
        let window = &src[anchor..src.len().min(anchor + 400)];
        assert!(window.contains("report_me_shader_list_unavailable"),
            "the no-list exit must report into the player's list; it is the only place that knows the gate was empty:\n{window}");
    }

    /// A KK card asked for head-side accessory `cat 123 id 216` from a mod it lacks. Only the **top** list has an id
    /// 216 (チャイナドレス), and that answer was being worn: 8 china meshes with blank textures, on 9 of 12 cards.
    /// Nothing of another category is ever worn, and the refusal says what it refused and what it found.
    #[test]
    fn an_id_that_only_another_category_has_is_a_collision_not_the_item() {
        let _gate = test_gate();
        let mut vanilla = ChaListCatalog::default();
        let row = |cat, id, name: &str| crate::list::ListEntry { category_no: cat, id, name: name.into(), ..Default::default() };
        vanilla.by_id.insert((105, 216), row(105, 216, "チャイナドレス"));
        vanilla.by_id.insert((123, 7), row(123, 7, "a real head-side accessory"));
        let mut lists = HashMap::new();
        begin_card(0x5eed_0216);
        assert!(crate::lookup_entry(&vanilla, &mut lists, None, "com.DeathWeasel.AccessoryHairFront", 123, 216, 216).is_none(),
            "the china dress is not a head-side accessory");
        // Asking again says nothing more (once per category, id and GUID).
        assert!(crate::lookup_entry(&vanilla, &mut lists, None, "com.DeathWeasel.AccessoryHairFront", 123, 216, 216).is_none());
        // Positive control: an id this category really has is still answered, and silently.
        assert_eq!(crate::lookup_entry(&vanilla, &mut lists, None, "", 123, 7, 7).map(|e| e.name),
            Some("a real head-side accessory".to_string()));
        let rows: Vec<String> = empty_slots().into_iter().filter(|r| r.contains("part=other-category")).collect();
        assert_eq!(rows.len(), 1, "said once per (category, id, guid): {rows:?}");
        assert!(rows[0].contains("cat=123 id=216") && rows[0].contains("source=cat105:チャイナドレス"), "{}", rows[0]);
        clear_empty_slots();
    }

    /// The catalogue pass arrives first on half of the gaps (235 of 437 on the 47 KK cards that open) and its `Gap`
    /// has no reason field, so the row the player saw said only *that* the slot is empty. The push pass has the
    /// `why`: a later arrival that carries one replaces a stored row that has none, and it is still one row.
    #[test]
    fn a_later_arrival_with_a_reason_replaces_the_row_that_had_none() {
        let _gate = test_gate();
        begin_card(0x9a9_0001);
        // Catalogue pass first: no `source=`, no `why=`.
        log("card", 0, &[gap("top", 105, 42, "com.someone.mod")]);
        let first = empty_slots();
        assert_eq!(first.len(), 1, "{first:?}");
        assert!(first[0].contains("pass=catalogue") && !first[0].contains(" why="), "{}", first[0]);
        // Push pass reaches the same slot later, with the reason.
        report_empty_slot(0, "top", 105, 42, "com.someone.mod", "", "no archive here declares its GUID");
        let rows = empty_slots();
        assert_eq!(rows.len(), 1, "still one row per slot: {rows:?}");
        assert!(rows[0].contains("why=no archive here declares its GUID"),
            "the row the player is shown must be the one that says why: {}", rows[0]);
        // And the other direction does not downgrade: a bare later arrival keeps the reason.
        log("card", 0, &[gap("top", 105, 42, "com.someone.mod")]);
        let rows = empty_slots();
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert!(rows[0].contains(" why="), "a row with a reason is never replaced by one without: {}", rows[0]);
        clear_empty_slots();
    }

    #[test]
    fn severe_is_her_body_bare_or_her_hair_gone() {
        assert!(is_severe(&gaps(&["top", "bottom"]), true));
        assert!(is_severe(&gaps(&["top"]), false), "a dress that was all she wore");
        assert!(!is_severe(&gaps(&["top"]), true), "her skirt is still on");
        assert!(!is_severe(&gaps(&["gloves", "socks", "accessory"]), true));
        assert!(is_severe(&gaps(&["hair"]), true));
        assert!(is_severe(&gaps(&["hair_accessory"]), true));
        assert!(!is_severe(&[], false));
    }
}
