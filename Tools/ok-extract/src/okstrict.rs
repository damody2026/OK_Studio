//! An OK card opens from its own data and the base library's shared resources, nothing else (strict open).
//!
//! What the card reads of its third-party mods (their archives under `mods/`: listings, entries, the models of their
//! bundles) comes from its pack (`okLc`); what its open asks of the whole mods tree (merged item catalogue, GUID
//! lookups, uncensor manifests...) from its answers (`okLt`, tree_answers.rs). The base library serves the original
//! game and the shared mods (`shared_mods.txt`: uncensor bodies, global fixes, shadow ramps, MaterialEditor shaders)
//! and nothing else: the third-party mods it records (`sources.okidx` knows ~7300 archives; their models are not
//! shared resources, listed in `models/.gitignore`) are never read, listed or scanned. Anything else the open would need is a
//! gap, and the open fails naming it: nothing falls back to the tree.
//!
//! Sealing (`seal`): an OK card made before this, or on a library holding third-party models (which then never went
//! into its pack), gets its answers recorded, then is opened in completing mode: whatever the strict open would miss
//! and the library has is copied into the card's pack. A strict open of the sealed card needs nothing else.
//!
//! Converting (`oklib::convert_card`): an original card becomes an OK card in one pass. Every outfit is opened once in
//! converting mode: the tree's answers are recorded (the scans behind them run in their own pool, `scanning`, where
//! nothing they read is the card's), the third-party data the library holds is copied (as when sealing) and what only
//! the zipmods hold is recorded from them (`oklib::begin_card_pack`). Whatever neither has is a gap.
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::oklib::Id;

/// The strict open of one OK card (shared by the opens of its outfits while it is sealed).
#[derive(Default)]
pub struct Strict {
    gaps: Mutex<BTreeSet<String>>,
    /// Completing (sealing): what the library served in place of the card's own data, for the card's pack.
    adds: Option<Mutex<Additions>>,
    /// Converting an original card: the tree's answers are recorded meanwhile, and what the library lacks is read
    /// from the zipmods.
    converting: bool,
}

/// Library data a card being sealed reads of its third-party mods.
#[derive(Default)]
pub struct Additions {
    pub index: crate::gamefs::Index,
    /// (model, query, args) -> stored value.
    pub records: BTreeMap<(Id, String, Vec<u8>), Vec<u8>>,
}

impl Strict {
    pub fn completing() -> Arc<Strict> { Arc::new(Strict { gaps: Mutex::default(), adds: Some(Mutex::default()), converting: false }) }
    pub fn converting() -> Arc<Strict> { Arc::new(Strict { gaps: Mutex::default(), adds: Some(Mutex::default()), converting: true }) }
    /// A player's open: nothing is being completed or recorded.
    pub fn only_reads(&self) -> bool { self.adds.is_none() }
    pub fn gaps(&self) -> Vec<String> { self.gaps.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect() }
    pub fn take_additions(&self) -> Additions {
        self.adds.as_ref().map(|a| std::mem::take(&mut *a.lock().unwrap_or_else(|e| e.into_inner()))).unwrap_or_default()
    }
}

/// The card being sealed: the opens of its outfits share this (completing) strict open.
static SEALING: Mutex<Option<Arc<Strict>>> = Mutex::new(None);
pub fn begin_sealing() -> Arc<Strict> {
    let strict = Strict::completing();
    *SEALING.lock().unwrap_or_else(|e| e.into_inner()) = Some(strict.clone());
    strict
}
pub fn end_sealing() { *SEALING.lock().unwrap_or_else(|e| e.into_inner()) = None; }
/// The strict open for an OK card being mounted.
pub fn for_open() -> Arc<Strict> {
    SEALING.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

/// The strict open this thread works for (none while a tree scan runs, nor while answers are recorded for sealing:
/// those ask the tree on purpose).
pub fn active() -> Option<Arc<Strict>> {
    if SCANNING.with(|s| s.get()) { return None; }
    let strict = crate::oklib::pack_scope()?.strict.clone()?;
    if crate::tree_answers::recording() && !strict.converting { return None; }
    Some(strict)
}

/// This thread converts an original card (see the module notes).
pub fn converting() -> bool { active().is_some_and(|s| s.converting) }

/// A conversion's opens after the first outfit only read (OK_CONVERT_READ_ONLY=1, an experiment; do not use for cards
/// that ship): the pure work that turns what was read into the character (texture decoding to PNG, colour and GPU
/// bakes, composites) is skipped. Unsafe as it stands: a query first computed in such an open (an accessory only a
/// later outfit or garment state uses) records what the skipped step left, e.g. a 1?1 placeholder texture inside a
/// card-own `meshes_for_maindata` (raiden_shogun pf_acs_tassel), and no strict open notices. A conversion holds a
/// process lock (one at a time), so this is global.
static READ_ONLY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn set_read_only(on: bool) { READ_ONLY.store(on, std::sync::atomic::Ordering::Relaxed); }
/// The pure assembly steps run (false while a conversion's later outfits only read).
pub fn assembling() -> bool { !READ_ONLY.load(std::sync::atomic::Ordering::Relaxed) }

thread_local! { static SCANNING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// A scan of the whole mods tree behind a question an OK card answers itself (tree_answers.rs). While converting it
/// runs in a pool of its own whose threads are marked: what it reads is the tree's, never copied into the card (and
/// a value it leaves in a memo is read again by the card's own open, which copies it). Elsewhere it just runs.
pub fn scanning<R: Send>(scan: impl FnOnce() -> R + Send) -> R {
    if !converting() { return scan(); }
    static POOL: std::sync::OnceLock<Option<rayon::ThreadPool>> = std::sync::OnceLock::new();
    let pool = POOL.get_or_init(|| rayon::ThreadPoolBuilder::new()
        .num_threads(crate::cpu_threads().max(2)).thread_name(|i| format!("OKTreeScan{i}"))
        .start_handler(|_| SCANNING.with(|s| s.set(true))).build().ok());
    match pool { Some(pool) => pool.install(scan), None => { SCANNING.with(|s| s.set(true)); let r = scan(); SCANNING.with(|s| s.set(false)); r } }
}

thread_local! {
    static GAPS_ON_THREAD: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static KEYING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static AHEAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Work done **ahead of the open, in case it is wanted** (`entries::prefetch_garment_textures`): what it cannot answer is
/// no gap of the card. The step that draws asks for itself, of the sources it really uses, and that question is charged as
/// ever. A garment whose list names one of the body's pictures (`[moderchan]nailstep gloves`: `cf_body_00_t`) takes it from
/// the body; looking ahead asked the glove's own bundle, a question no conversion asks (it does not look ahead) and so no
/// card has an answer to: 13 of the 130 cards here failed their strict open over a picture nobody draws (2026-12-24).
///
/// The thread's gap count still goes up, so that no memo keeps the empty answer for the step that draws.
/// `OK_AHEAD_GAPS=1` charges them again.
pub fn ahead<R>(work: impl FnOnce() -> R) -> R {
    struct Restore(bool);
    impl Drop for Restore { fn drop(&mut self) { AHEAD.with(|a| a.set(self.0)); } }
    let _restore = Restore(AHEAD.with(std::cell::Cell::get));
    AHEAD.with(|a| a.set(crate::profile::var("OK_AHEAD_GAPS").as_deref() != Ok("1")));
    work()
}

/// A question asked **only to build a cache or memo key** (`entries::entry_sql_key_view`): under a strict open it is
/// answered as nothing and **charges no gap**, because a key that degrades is a cache miss, never a wrong picture.
///
/// This is not a loosening of the strict open. The answer is the same either way: `tree_answers::unanswered` already
/// returns `None` to the caller, so the key already comes out of the vanilla path -- all the gap did was report a
/// card as unsealed over a question whose answer never reached the image. Two of the hundred crowd cards failed on
/// exactly this and nothing else (C011, C071, 2026-11-04 vintage): one `okLt override abdata/chara/...unity3d`
/// raised from `entry_sql_key_view` while keying an accessory entry, and the reader therefore refused the card.
///
/// It stays narrow on purpose: a question the **picture** asks is raised from its own call site and still charges a
/// gap (C032's `okLt cat 431 9` comes from `catalog_textures::apply_clothes_emblems`, its `override
/// mt_mask_inner_00` from `clothes_texture::composite_overlay_rgba`, and those are the image). Nesting restores the
/// previous value, so a drawing step inside a keyed one is not silenced by accident -- there is none today, and the
/// guard costs one `Cell`.
pub fn for_key<R>(ask: impl FnOnce() -> R) -> R {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) { KEYING.with(|k| k.set(self.0)); }
    }
    let _restore = Restore(KEYING.with(std::cell::Cell::get));
    KEYING.with(|k| k.set(true));
    ask()
}

/// This thread is inside `for_key`: the answer being computed goes into a key, not into the image.
pub fn keying() -> bool { KEYING.with(std::cell::Cell::get) }

thread_local! { static LATE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// A question the opens began to ask after cards had been converted, whose answer only adds to the picture (her face
/// detail, 2026-12-23): a card that recorded none is drawn as it was before, and is not refused for it. Its conversion,
/// a card made from now on, asks and records it like any other.
pub fn late<R>(ask: impl FnOnce() -> R) -> R {
    struct Back(bool);
    impl Drop for Back { fn drop(&mut self) { LATE.with(|l| l.set(self.0)); } }
    let _back = Back(LATE.with(|l| l.replace(true)));
    ask()
}

/// How many gaps this thread has met: a memo (entries.rs `pack_memo`) keeps nothing made while one was met, or the
/// next open of the card reused the stand-in answer and opened without the gap (C050..C060 2026-11-15).
pub fn gaps_on_thread() -> u64 { GAPS_ON_THREAD.with(std::cell::Cell::get) }

/// A gap of the strict open on this thread (nothing when there is none).
pub fn gap(what: impl FnOnce() -> String) {
    let Some(s) = active() else { return };
    GAPS_ON_THREAD.with(|n| n.set(n.get() + 1));
    if AHEAD.with(std::cell::Cell::get) { return; }
    let what = what();
    if LATE.with(std::cell::Cell::get) { crate::ok_log!("ok-extract: this card was made before {what} was asked: without it"); return; }
    // OK_STRICT_TRACE=<text>: where a gap containing it comes from.
    // In the game the trace goes to its log too (no console there): which thread, its own open or the fallback.
    if std::env::var("OK_STRICT_TRACE").is_ok_and(|t| what.contains(&t)) {
        let line = format!("ok-extract: strict gap {what} on thread {:?} (own pack scope: {}) at\n{}",
            std::thread::current().name(), crate::oklib::pack_scope_here(), std::backtrace::Backtrace::force_capture());
        eprintln!("{line}");
        crate::ffi::ffi_log(2, &line);
    }
    s.gaps.lock().unwrap_or_else(|e| e.into_inner()).insert(what);
}

/// Copies library data into the card being sealed: true when this open is one (`add` ran).
pub fn complete(add: impl FnOnce(&mut Additions)) -> bool {
    let Some(s) = active() else { return false };
    let Some(adds) = s.adds.as_ref() else { return false };
    add(&mut adds.lock().unwrap_or_else(|e| e.into_inner()));
    true
}

/// This thread works for a card being sealed.
pub fn completing() -> bool { active().is_some_and(|s| s.adds.is_some()) }
/// A card being sealed asks a query of its own model (one only third-party mods use) that neither its pack nor the
/// library holds: every open used to compute it from what is stored; the value is kept in the card (`keep_record`).
pub fn completing_model(id: &Id) -> bool { completing() && !library_model(id) && shared().is_some_and(|s| s.present(id)) }
pub fn keep_record(id: &Id, query: &str, args: &[u8], raw: Vec<u8>) {
    complete(|a| { a.records.entry((*id, query.to_owned(), args.to_vec())).or_insert(raw); });
}

/// Under a strict open: the library may serve this game path (outside `mods/`, or a shared mod's).
pub fn library_path(key: &str) -> bool {
    if !(key == "mods" || key.starts_with("mods/")) { return true; }
    shared().is_some_and(|s| s.whole(key))
}
/// Under a strict open: the library may serve this entry of a mod archive.
pub fn library_entry(zip: &str, entry: &str) -> bool {
    let label = format!("{zip}|{}", entry.replace('\\', "/")).to_ascii_lowercase();
    shared().is_some_and(|s| s.entry(&label))
}
/// Under a strict open: the library may serve this archive's listing (a shared mod, or one a shared bundle is in).
pub fn library_zip(zip: &str) -> bool { shared().is_some_and(|s| s.zip(zip)) }

/// Under a strict open: the library may serve this **directory's** listing -- the folder of a shared mod, or a folder
/// on the way to one.
///
/// `library_path` cannot answer this. A shared folder is listed as `mods/betterpenetration/`, with the trailing
/// slash, and `whole` asks `key.starts_with(line)`, so the folder's **own** key (`mods/betterpenetration`, no slash)
/// matches nothing: everything inside it is shared and the folder itself is not. Listing it was then a gap, which
/// before 2026-12-17 failed the whole open -- `GAMEFS read_dir mods/betterpenetration` is the one thing
/// `CrowdAPNG`'s C008, C014 and C083 lack, and one per card in all 19 of a 20-card conversion sample.
///
/// This serves the **library's own recorded listing** (`gamefs` `st.index.dirs`), never a walk of the real mods tree:
/// an open may not read that tree (the user, 2026-11-24).
pub fn library_listing(key: &str) -> bool {
    // `OK_LIBRARY_LISTING=0` puts the refusal back, so one exe can be measured both ways -- the same method the
    // migration view's `OK_MIGRATE_VIEW` exists for. Without it, "what did this change cost or gain" needs two builds,
    // and the comparison quietly becomes two different programs.
    if crate::profile::var("OK_LIBRARY_LISTING").as_deref() == Ok("0") { return false; }
    if !(key == "mods" || key.starts_with("mods/")) { return true; }
    let prefix = format!("{key}/");
    shared().is_some_and(|s| s.whole(key) || s.lines.iter().any(|l| l.starts_with(&prefix)
        || (l.ends_with('/') && prefix.starts_with(l.as_str()))))
}
/// The active library has a shared-mods list (`shared_mods.txt`); without one nothing under mods/ counts as shared.
pub fn shared_list_available() -> bool {
    let Some(lib) = crate::oklib::active_dir() else { return false };
    [lib.join("shared_mods.txt"), lib.join("../../../Tools/base_library_shared_mods.txt")].iter().any(|p| p.is_file())
        && lib.join("models").join(".gitignore").is_file()
}
/// An original card's narrow mods view (gamefs::NarrowMods): whether `key` (a logical `mods/...` path, lower case) is a
/// shared mod or a folder on the way to one, so the view lists it. Shared mods count for every card (uncensor bodies,
/// global fixes, shadow ramps, MaterialEditor shaders), the same rule an OK card's strict open uses.
pub fn shared_mods_visible(key: &str, dir: bool) -> bool {
    shared().is_some_and(|s| if dir {
        let prefix = format!("{key}/");
        s.named.iter().any(|l| l.starts_with(&prefix) || (l.ends_with('/') && prefix.starts_with(l.as_str())))
    } else { s.zip_named(key) })
}
/// Under a strict open: the library may serve this model: it holds it, and not as one only third-party mods use.
pub fn library_model(id: &Id) -> bool {
    shared().is_some_and(|s| s.excluded.as_ref().is_some_and(|e| !e.contains(id)) && s.shared_present(id))
}

/// Under a strict open: may the library's **recorded answer** to `query` be reused for this card, given that the
/// library may serve the model at all (`library_model`)?
///
/// The two are not the same question. A record's key is (model, method, args), and some answers also depend on things
/// the key does not carry -- the clothing states this open requested, the narrowed mods view, what was in view when it
/// was computed. The library's records were filled by whatever conversion ran there; the card's pack recorded the
/// answers to **this** card's questions. So an answer of the first kind may be shared, one of the second kind may not,
/// and a library answer of the second kind fails quietly, because the library does answer -- just a different question
/// (2026-11-24: C049 outfits 1 and 6 lost o_thihisocks_thigh_R with no gap, Docs/CARD_OPEN_PERF_20261117.md 蝚砌?蝭).
///
/// `OK_OWN_ANSWERS` names the queries whose answers must come from the card's own pack: a comma-separated list of
/// method names, or `*` for every query. It is how the list below was found (flip the shared rule, force all, then
/// narrow until the dumps come back byte-identical), and it stays as the switch for anyone checking it again.
pub fn library_answer(query: &str) -> bool {
    static OWN: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    let own = OWN.get_or_init(|| std::env::var("OK_OWN_ANSWERS").unwrap_or_default()
        .split(',').map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty()).collect());
    if own.iter().any(|s| s == "*") { return false; }
    let query = query.to_ascii_lowercase();
    !own.iter().any(|s| query.contains(s.as_str()))
}

/// The library's shared mods (`shared_mods.txt`) and its models that are not shared resources (`models/.gitignore`, an
/// old file name: the library is not in version control), both written by `--oklib shared-ignore`.
/// (`named`: `lines` without a whole-tree `mods/` line. That line says the library may serve every archive; it does
/// not say every zipmod belongs in an original card's narrow mods view, which is what `shared_mods_visible` answers --
/// taking it literally there would put all ~7300 zipmods back in the view and undo 蝚砍蝭 (8.9 s -> 1.9 s), bugs
/// included.)
/// `excluded`: the models the library may not answer for. `None` means *all of them* -- the list is not there to be
/// read, so nothing of the library is treated as shared (see `Shared::load`).
struct Shared { lines: Vec<String>, named: Vec<String>, excluded: Option<HashSet<Id>>, lib: PathBuf, present: Mutex<HashMap<Id, bool>> }

impl Shared {
    fn load(lib: &Path) -> Result<Shared, String> {
        let list = [lib.join("shared_mods.txt"), lib.join("../../../Tools/base_library_shared_mods.txt")].into_iter()
            .find(|p| p.is_file()).ok_or_else(|| format!("{}: no shared_mods.txt (ok-extract --oklib shared-ignore)", lib.display()))?;
        let lines: Vec<String> = std::fs::read_to_string(&list).map_err(|e| format!("{}: {e}", list.display()))?.lines()
            .map(|l| l.trim().replace('\\', "/").to_ascii_lowercase()).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
        let named: Vec<String> = lines.iter().filter(|l| l.as_str() != "mods/").cloned().collect();
        // **No non-shared list: every model of the library counts as non-shared.** The list names the models only
        // third-party mods use, which the library may not answer for; without it there is no way here to tell those
        // from the vanilla ones (the source labels live in `sources.okidx`, and reading it means standing the file
        // gateway up again, which an open cannot do mid-flight). So the whole library stops answering for models and
        // the parts come from the card's own pack, the installation or the zipmods beside the card -- missing where
        // none of those has them, never another mod's model put in their place. This is a half-built library (a
        // `shared-ignore` that has not been run yet), and it used to stop the open dead: the user's rule is that the
        // card opens and what is missing is missing (2026-12-17).
        let ignore = lib.join("models").join(".gitignore");
        let excluded = match std::fs::read_to_string(&ignore) {
            Ok(text) => Some(text.lines()
                .filter_map(|l| l.trim().rsplit('/').next()?.strip_suffix(".okmodel").and_then(crate::oklib::id_from_hex_pub))
                .collect::<HashSet<Id>>()),
            Err(e) => {
                let line = format!("ok-extract: {} cannot be read ({e}), so this library answers for no model at all: \
                    parts it would have served come from the card, the installation or the zipmods beside the card, \
                    and are missing where none of those has them. Rebuild the list with: ok-extract <game> --oklib \
                    shared-ignore {}", ignore.display(), lib.display());
                eprintln!("{line}");
                crate::ffi::ffi_log(0, &line);
                None
            }
        };
        Ok(Shared { lines, named, excluded, lib: lib.to_owned(), present: Mutex::default() })
    }
    /// The library has model `id` (a model only a card's own zipmod has is not shared, whatever the ignore list).
    fn present(&self, id: &Id) -> bool {
        *self.present.lock().unwrap_or_else(|e| e.into_inner()).entry(*id).or_insert_with(|| crate::oklib::model_file(&self.lib, id).is_file())
    }
    /// The library itself has model `id` (a local library holds only models third-party mods use: never shared).
    fn shared_present(&self, id: &Id) -> bool { self.present(id) && crate::oklib::model_path(&self.lib, id).is_file() }
    /// The same rule as `shared-ignore`: original sources, list bundles of any archive, listed folders, archives and bundles.
    fn entry(&self, label: &str) -> bool {
        !label.starts_with("mods/") || label.contains("|abdata/list/") || self.lines.iter().any(|s| {
            if s.ends_with('/') { label.starts_with(s.as_str()) }
            else if s.contains('|') { label == s }
            else { label.strip_prefix(s.as_str()).is_some_and(|rest| rest.starts_with('|')) }
        })
    }
    /// A whole archive or file the library serves.
    fn whole_in(lines: &[String], key: &str) -> bool {
        lines.iter().any(|s| if s.ends_with('/') { key.starts_with(s.as_str()) } else { !s.contains('|') && key == s })
    }
    fn zip_in(lines: &[String], key: &str) -> bool {
        Self::whole_in(lines, key) || lines.iter().any(|s| s.split_once('|').is_some_and(|(zip, _)| zip == key))
    }
    fn whole(&self, key: &str) -> bool { Self::whole_in(&self.lines, key) }
    /// An archive whose listing the library serves.
    fn zip(&self, key: &str) -> bool { Self::zip_in(&self.lines, key) }
    /// The same over the named lines only (`named`): an archive a card's view lists because some card may use it.
    fn zip_named(&self, key: &str) -> bool { Self::zip_in(&self.named, key) }
}

fn shared() -> Option<Arc<Shared>> {
    static LOADED: Mutex<Option<HashMap<PathBuf, Result<Arc<Shared>, String>>>> = Mutex::new(None);
    let lib = crate::oklib::active_dir()?;
    let found = LOADED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).entry(lib.clone())
        .or_insert_with(|| Shared::load(&lib).map(Arc::new)).clone();
    match found {
        Ok(s) => Some(s),
        Err(e) => { gap(|| e); None }
    }
}

/// The gaps of the OK-card open that just ran, for the tools that must still treat them as failures
/// (`--oklib verify`, `hair-check`, `ok_cards.lua verify`). **The open itself no longer fails on them**: the user's
/// rule is that an OK card always draws her and a mod part it cannot answer for is simply missing, never a card that
/// does not exist (AGENTS.md; proven necessary on 2026-12-17, when one unrecorded question made every freshly
/// converted card vanish). Degrading silently would be worse than failing, so `report_open_gaps` says it in both logs
/// -- and the gate the failure used to be lives on in those tools, which is where a conversion bug belongs.
static OPEN_GAPS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Says what this open could not answer, and remembers it for `take_open_gaps`. The open goes on.
pub fn report_open_gaps(card: &Path, gaps: &[String]) {
    let line = format!("ok-extract: {} opened without {} answer(s) its open asked for [{}] -- those parts are \
        missing, the rest of her is drawn ({}): {}", card.display(), gaps.len(), gap_kinds(gaps),
        "ok-extract X:/NoGame --oklib seal <base library> <card> completes it",
        gaps.iter().take(12).map(String::as_str).collect::<Vec<_>>().join("; "));
    eprintln!("{line}");
    crate::ffi::ffi_log(1, &line);
    *OPEN_GAPS.lock().unwrap_or_else(|e| e.into_inner()) = gaps.to_vec();
}

/// The gaps of the last OK-card open, cleared by the read.
pub fn take_open_gaps() -> Vec<String> { std::mem::take(&mut *OPEN_GAPS.lock().unwrap_or_else(|e| e.into_inner())) }

/// How many gaps of each kind, most first (`GAMEFS zip-entry x3, okLt override x1`). A count by kind is what says
/// which recording hole to close first: the list of twenty gaps does not, and twenty cards' lists even less so.
pub fn gap_kinds(gaps: &[String]) -> String {
    let mut by_kind: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for g in gaps {
        // The kind is the leading words that are not an argument: `GAMEFS read_dir`, `okLt guids`, `UNMEMOIZED
        // ParsedBundle::with_serialized`, `model`, `dbone_sets`. Two words where the first is a channel name, else one.
        let mut it = g.split_whitespace();
        let kind = match (it.next(), it.next()) {
            (Some(a @ ("GAMEFS" | "okLt" | "UNMEMOIZED")), Some(b)) => format!("{a} {b}"),
            (Some(a), _) => a.to_owned(),
            (None, _) => continue,
        };
        *by_kind.entry(kind).or_default() += 1;
    }
    let mut rows: Vec<(String, usize)> = by_kind.into_iter().collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    rows.iter().map(|(k, n)| format!("{k} x{n}")).collect::<Vec<_>>().join(", ")
}

/// The error of a strict open that had gaps.
pub fn failure(card: &Path, gaps: &[String]) -> String {
    let shown: Vec<&str> = gaps.iter().take(12).map(String::as_str).collect();
    // "{n} question(s)", not "{n} thing(s)": one unanswered question can name twenty missing mods, and "1 thing" sent
    // someone looking for a single one (2026-11-19). Each gap now says its own count.
    format!("{}: the OK card has {} unanswered question(s) its open needs (neither in its okLc/okLt nor shared resources of the base \
        library; ok-extract X:/NoGame --oklib seal <base library> <card> completes it): {}{}", card.display(), gaps.len(),
        shown.join("; "), if gaps.len() > shown.len() { "; ..." } else { "" })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn shared() -> Shared {
        let lines: Vec<String> = vec!["mods/sideloader modpack - kks_uncensorselector/".into(), "mods/sideloader modpack/[dak]cgramp.zipmod".into(),
            "mods/sideloader modpack/tansen/[tansen] eyes skin v2.0.zipmod|abdata/chara/mt_eye_00.unity3d".into()];
        // No whole-tree `mods/` line here, so the named lines are all of them (see `Shared::named`).
        Shared { named: lines.clone(), lines, excluded: Some(HashSet::new()), lib: PathBuf::new(), present: Mutex::default() }
    }
    #[test]
    fn shared_mods_rule() {
        let s = shared();
        // Original sources and list bundles of any archive.
        assert!(s.entry("abdata/chara/co_top_00.unity3d"));
        assert!(s.entry("mods/a/[x] top.zipmod|abdata/list/characustom/x.unity3d"));
        // Listed folder, archive, single bundle.
        assert!(s.entry("mods/sideloader modpack - kks_uncensorselector/body.zipmod|abdata/chara/x.unity3d"));
        assert!(s.entry("mods/sideloader modpack/[dak]cgramp.zipmod|abdata/ramp.unity3d"));
        assert!(s.entry("mods/sideloader modpack/tansen/[tansen] eyes skin v2.0.zipmod|abdata/chara/mt_eye_00.unity3d"));
        assert!(!s.entry("mods/sideloader modpack/tansen/[tansen] eyes skin v2.0.zipmod|abdata/chara/other.unity3d"));
        // A third-party archive.
        assert!(!s.entry("mods/a/[x] top.zipmod|abdata/chara/top.unity3d"));
        assert!(s.whole("mods/sideloader modpack/[dak]cgramp.zipmod") && !s.whole("mods/a/[x] top.zipmod"));
        // An archive with one shared bundle: its listing is served, its other entries are not.
        assert!(s.zip("mods/sideloader modpack/tansen/[tansen] eyes skin v2.0.zipmod"));
        assert!(!s.whole("mods/sideloader modpack/tansen/[tansen] eyes skin v2.0.zipmod"));
    }
}
