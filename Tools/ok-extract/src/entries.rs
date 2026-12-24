//! List entries to meshes: the entry memo and its keys, garment-state rules, background opens, the entry prefetch and mesh extraction of hair, clothes and accessories.
use super::*;

thread_local! {
    /// The view the entry memos were filled in (extract_session).
    pub(crate) static ENTRY_EPOCH: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

pub(crate) fn clear_entry_memo() {
    ENTRY_MEMO.with(|m| m.borrow_mut().clear());
    ACCESSORY_SOURCE_MEMO.with(|m| m.borrow_mut().clear());
    VIEW_MEMO.with(|m| m.borrow_mut().clear());
}

thread_local! {
    /// Results of an open's stages that do not depend on the outfit or garment states (or that say so in their key),
    /// kept for the view's next opens like the entry memo: a conversion opens every outfit in six garment states, 42
    /// opens of one card that loaded the same base bundles and catalogue each time. Their reads were recorded by the
    /// view's first open into the same pack.
    static VIEW_MEMO: std::cell::RefCell<std::collections::HashMap<String, std::rc::Rc<dyn std::any::Any>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

thread_local! {
    /// This thread is in an open (extract_session_from_info), whose view VIEW_MEMO holds. Other threads (prefetch
    /// helpers, pool work) never clear theirs when the view changes, so they compute afresh.
    static IN_VIEW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
/// Marks this thread as in an open for its duration (VIEW_MEMO answers only there).
pub(crate) struct ViewMemoScope(bool);
impl ViewMemoScope {
    pub(crate) fn begin() -> Self { ViewMemoScope(IN_VIEW.with(|v| v.replace(true))) }
}
impl Drop for ViewMemoScope {
    fn drop(&mut self) { IN_VIEW.with(|v| v.set(self.0)); }
}

thread_local! { static STATE_VARIANT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// This thread's opens are a conversion's garment-state variants of an outfit already opened in its own states
/// (oklib::make_ok_card): only what those states read is needed of them, the session is not kept.
pub(crate) fn state_variant_open() -> bool { STATE_VARIANT.with(|v| v.get()) }
/// What a garment-state variant's open ends with once everything was read (extract_session_from_info): the session
/// is not assembled, its inputs (configuration, the card, the head) read the same in every state and the outfit's own
/// open read them.
pub const STATE_VARIANT_READ: &str = "garment-state variant read";
/// Marks this thread's opens as garment-state variants while alive.
pub(crate) struct StateVariantScope(bool);
impl StateVariantScope { pub(crate) fn begin() -> Self { StateVariantScope(STATE_VARIANT.with(|v| v.replace(true))) } }
impl Drop for StateVariantScope { fn drop(&mut self) { STATE_VARIANT.with(|v| v.set(self.0)); } }

/// A value `view_memo_put` kept for this view and key (None outside an open, or with OK_NO_VIEW_MEMO).
pub(crate) fn view_memo_get<T: Clone + 'static>(key: &str) -> Option<T> {
    if std::env::var_os("OK_NO_VIEW_MEMO").is_some() || !IN_VIEW.with(|v| v.get()) { return None; }
    VIEW_MEMO.with(|m| m.borrow().get(key).and_then(|v| v.downcast_ref::<T>().cloned()))
}
/// Keeps `value` for this view's later opens (no-op outside an open).
pub(crate) fn view_memo_put<T: 'static>(key: String, value: T) {
    if std::env::var_os("OK_NO_VIEW_MEMO").is_some() || !IN_VIEW.with(|v| v.get()) { return; }
    VIEW_MEMO.with(|m| m.borrow_mut().insert(key, std::rc::Rc::new(value)));
}

/// `make()` once per view and key (see VIEW_MEMO); a clone of it after. Outside an open: `make()`.
pub(crate) fn view_memo<T: Clone + 'static>(key: String, make: impl FnOnce() -> T) -> T {
    // OK_NO_VIEW_MEMO=1: every open computes it (to compare with the memo).
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *OFF.get_or_init(|| std::env::var_os("OK_NO_VIEW_MEMO").is_some()) || !IN_VIEW.with(|v| v.get()) { return make(); }
    if let Some(hit) = VIEW_MEMO.with(|m| m.borrow().get(&key).and_then(|v| v.downcast_ref::<T>().cloned())) { return hit; }
    let gaps = crate::okstrict::gaps_on_thread();
    let made = make();
    if crate::okstrict::gaps_on_thread() != gaps { return made; }
    VIEW_MEMO.with(|m| m.borrow_mut().insert(key, std::rc::Rc::new(made.clone())));
    made
}

thread_local! {
    // The same accessory bundle is selected by mesh, colour and assignment
    // stages of one slot. Share one acquisition within an installed-source
    // epoch (cleared with the entry memo); bounded because bundles are large.
    pub(crate) static ACCESSORY_SOURCE_MEMO: std::cell::RefCell<Vec<((Option<PathBuf>,String,String),Option<std::sync::Arc<(crate::unity::SourceBytes,Option<PathBuf>)>>)>>
        = const { std::cell::RefCell::new(Vec::new()) };
}

pub(crate) fn entry_sql_key(game_root: &Path, zip: Option<&Path>, entry: &ListEntry) -> String {let _spot=crate::profile::spot("entry_sql_key");
    if entry.main_ab.is_empty() { return String::new(); }
    // The same in every open of a view (crate::view_memo): finding the entry's bundle again took ~0.5 ms, for every
    // item of every open (ACCESSORY_SOURCE_MEMO keeps only four bundles).
    // The entry prefetch helpers ask for it of every item they extract too (a miss reads the entry's bundle, 10–30 ms).
    let key = format!("entry_sql_key|{}|{zip:?}|{}|{}", game_root.display(), entry.main_ab, entry.main_data);
    // **Within an open with prefetch helpers, its threads share the answer** (2026-12-22): the first thread to ask
    // works it out and the others wait for it. A helper works out the key of each item it is handed (that is where
    // the item's bundle is first read), and the open's own thread then asks for the same key: on an original card
    // (no pack, so `view_memo`, which is per thread) it read the bundle again just to name it.
    if let Some(share) = open_mesh_share() {
        let cell = share.sql_keys.lock().unwrap_or_else(|e| e.into_inner()).entry(key.clone()).or_default().clone();
        return cell.get_or_init(|| pack_memo(key, || entry_sql_key_view(game_root, zip, entry))).clone();
    }
    pack_memo(key, || entry_sql_key_view(game_root, zip, entry))
}

thread_local! {
    /// How many entry keys this thread worked out itself (`entry_sql_key_view` runs): the prefetch test reads it.
    static SQL_KEYS_WORKED_OUT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The key a `pack_memo` value is kept under. **The card's own `okLt` answers belong in it as well as the pack**:
/// two children of the same parents carry no pack of their own and open from their parents', so their pack identity
/// is equal while what they answer is not, and what a view memoises (the mods catalogue above all) is built from
/// those answers. Keyed on the pack alone, the second sibling opened in one process reused the first one's catalogue
/// and then asked a question only its own card answers -- `okLt cat 412 9992`, reported as an unsealed card when the
/// card was complete (2026-11-28, Docs/ERROR_LOG.md).
fn shared_memo_key(pack: &str, answers: &str, generation: u64, key: &str) -> String {
    format!("{pack}|{answers}|{generation}|{key}")
}

/// What any per-process memo of **what the library serves** depends on besides its own key: which card pack is
/// mounted (its own zipmods and the entries only it holds), that card's own `okLt` answers, and the fallback's
/// generation. `pack_memo` composes exactly these three around its key; anything else keyed on the library's answers
/// composes them with this, so the two cannot drift apart.
///
/// The archive cache in mods.rs learned this the hard way: keyed without it, a lookup made while no pack was mounted
/// (the 1-on-1 works her clothing rules out through `clothing_rules::native`, which mounts none) answered "no such
/// bundle" for an archive only the card's own pack holds, and the card's own open then reused that answer
/// (`okLt override abdata/chara/nashi/ns_babydoll.unity3d`, C000 outfit 2, 2026-12-02).
pub(crate) fn memo_scope() -> String {
    shared_memo_key(&crate::oklib::mounted_pack_identity(), &crate::oklib::mounted_answers_identity(),
        crate::gamefs::fallback_generation(), "")
}

#[cfg(test)]
mod shared_memo_key_tests {
    #[test]
    fn two_cards_that_share_a_pack_do_not_share_a_memo() {
        let key = |answers: &str| super::shared_memo_key("samepack", answers, 1, "mods_catalog|X:/NoGame/mods");
        assert_ne!(key("hers"), key("his"), "sisters answer differently; their memos must not be the same one");
        assert_eq!(key("hers"), key("hers"), "the same card's own opens (its outfits) still share it");
        // A card with no answers of its own keeps the behaviour it had before this was keyed on them.
        assert_eq!(super::shared_memo_key("samepack", "", 1, "k"), "samepack||1|k");
    }
}

type PackMemo = std::sync::Arc<dyn std::any::Any + Send + Sync>;
/// `pack_memo`'s values by card (the scope: its pack, its answers, the fallback's generation), the last card used at the end.
struct PackMemos(Vec<(String, std::collections::HashMap<String, PackMemo>)>);
static PACK_MEMOS: std::sync::Mutex<PackMemos> = std::sync::Mutex::new(PackMemos(Vec::new()));
/// Each value is one card's, of no use to the next: without a limit every card opened left its own (its mods' lists alone
/// ~0.5 MB) until the program closed.
const PACK_MEMO_CARDS: usize = 16;
impl PackMemos {
    fn of(&mut self, scope: String) -> &mut std::collections::HashMap<String, PackMemo> {
        let slot = match self.0.iter().position(|(s, _)| *s == scope) { Some(i) => self.0.remove(i), None => (scope, Default::default()) };
        if self.0.len() >= PACK_MEMO_CARDS { self.0.remove(0); }
        self.0.push(slot);
        &mut self.0.last_mut().unwrap().1
    }
}
/// Lets go of every `pack_memo` (`ok_release_source_caches`).
pub(crate) fn forget_pack_memos() { let old = std::mem::take(&mut PACK_MEMOS.lock().unwrap_or_else(|e| e.into_inner()).0); drop(old); }

#[cfg(test)]
mod pack_memo_tests {
    /// Reverse: drop the length check in `PackMemos::of` -- every card's stays.
    #[test]
    fn the_last_cards_memos_are_kept_and_no_more() {
        let mut m = super::PackMemos(Vec::new());
        for i in 0..40 { m.of(format!("card{i}")).insert("k".into(), std::sync::Arc::new(i)); m.of("card0".into()).insert("n".into(), std::sync::Arc::new(i)); }
        assert_eq!(m.0.len(), super::PACK_MEMO_CARDS);
        assert_eq!(m.of("card0".into()).len(), 2, "one used all along stays");
        assert_eq!(m.of("card39".into()).len(), 1);
        assert!(m.of("card1".into()).is_empty(), "one not used for long is gone");
    }
}
/// `make()` once per mounted card pack's tree (its identity and the fallback's generation) and key, for every thread
/// of its opens (the open's own, the entry prefetch helpers, pool work): a view_memo that the helpers share. Without a
/// pack (a game folder): view_memo.
pub(crate) fn pack_memo<T: Clone + Send + Sync + 'static>(key: String, make: impl FnOnce() -> T) -> T {
    let pack = crate::oklib::mounted_pack_identity();
    if pack.is_empty() || std::env::var_os("OK_NO_VIEW_MEMO").is_some() { return view_memo(key, make); }
    let scope = shared_memo_key(&pack, &crate::oklib::mounted_answers_identity(), crate::gamefs::fallback_generation(), "");
    let kept = PACK_MEMOS.lock().unwrap_or_else(|e| e.into_inner()).of(scope.clone()).get(&key).and_then(|v| v.downcast_ref::<T>().cloned());
    if let Some(hit) = kept { return hit; }
    let gaps = crate::okstrict::gaps_on_thread();
    let made = make();
    // A value made while the strict open met a gap is a stand-in: keeping it let the next open skip the gap.
    if crate::okstrict::gaps_on_thread() != gaps { return made; }
    PACK_MEMOS.lock().unwrap_or_else(|e| e.into_inner()).of(scope).insert(key, std::sync::Arc::new(made.clone()));
    made
}

fn entry_sql_key_view(game_root: &Path, zip: Option<&Path>, entry: &ListEntry) -> String {
    SQL_KEYS_WORKED_OUT.with(|c| c.set(c.get() + 1));
    // Everything asked here goes into a key, so a strict open charges no gap for it (`okstrict::for_key` says why).
    // The answer does not change: the override lookup already returns `None` to an OK card that has no answer for
    // it, and the key then comes from the vanilla path -- which is what it came from before.
    match crate::okstrict::for_key(|| accessory_bundle_source(game_root, zip, entry)).and_then(|(_,source)|source) {
        Some(source) => crate::sqlcache::zip_key(&source, &entry.main_ab),
        None => crate::sqlcache::file_key(&game_root.join("abdata").join(&entry.main_ab)),
    }
}

pub(crate) fn entry_prefab_variant_key(category: i32, shake_enabled: bool, clothes_states: [u8; 9]) -> String {
    // Parsed clothes prefabs have already dropped inactive n_top/n_bot/etc.
    // nodes. Their cache identity must include the runtime DrawClothes state;
    // a card can request several states of the same bundle in one process.
    if (105..=112).contains(&category) || (200..=212).contains(&category) {
        let states = clothes_states.iter().map(u8::to_string).collect::<Vec<_>>().join("");
        format!("shake={shake_enabled}|clothes={states}")
    } else {
        format!("shake={shake_enabled}")
    }
}

/// `ChaControl.SetClothesState` (decompiled, lines 2121-2244): a missing
/// StateType has no dictionary and accepts the requested value unchanged.
/// Type 0 allows 0/1/3, type 1 allows 0/3, type 2 allows all four.
pub(crate) fn set_clothes_state(
    states: &mut [u8; 9], kind: usize, mut state: u8,
    state_type: Option<u8>, not_bot: bool, not_shorts: bool,
    shoe_types: [Option<u8>; 2],
) {
    let previous = states[kind];
    if let Some(ty @ 0..=2) = state_type {
        loop {
            let allowed = match ty { 0 => state != 2, 1 => state == 0 || state == 3, _ => true };
            if allowed { states[kind] = state; break; }
            state = (state + 1) % 4;
            if state == previous { break; }
        }
    } else {
        states[kind] = state;
    }
    let linked = match kind {
        0 if not_bot => Some(1), 1 if not_bot => Some(0),
        2 if not_shorts => Some(3), 3 if not_shorts => Some(2),
        _ => None,
    };
    if let Some(other) = linked {
        if states[kind] == 3 { states[other] = 3; }
        else if states[other] == 3 { states[other] = state; }
    }
    if kind == 7 || kind == 8 {
        let other = if kind == 7 { 8 } else { 7 };
        if state != 0 || shoe_types[other - 7].is_some_and(|ty| ty <= 2) {
            states[other] = state;
        }
    }
}

pub(crate) fn resolve_clothes_states(
    requested: [u8; 9], types: [Option<u8>; 9], not_bot: bool, not_shorts: bool,
) -> [u8; 9] {
    // UpdateClothesStateAll calls SetClothesState in enum order. The value
    // passed to linked slots is the post-cycle request, not the prior value.
    let mut states = [0u8; 9];
    for kind in 0..9 {
        set_clothes_state(&mut states, kind, requested[kind], types[kind],
            not_bot, not_shorts, [types[7], types[8]]);
    }
    states
}

/// `AddClothesStateKind` adjusts state menus when the adjacent garment owns
/// the DEF node. Presence comes from that specific prefab's reference tree.
pub(crate) fn adjust_clothes_state_types(
    mut types: [Option<u8>; 9], refs: [bool; 4], not_bra: bool, not_shorts: bool,
) -> [Option<u8>; 9] {
    let mut top = types[0].unwrap_or(3);
    let mut bot = types[1].unwrap_or(3);
    if bot != 0 && refs[0] {
        if top == 0 { bot = 0; }
        else if top == 1 && bot == 2 { bot = 1; }
    }
    if top != 0 && refs[1] {
        if bot == 0 { top = 0; }
        else if bot == 1 && top == 2 { top = 1; }
    }
    types[0] = (top <= 2).then_some(top);
    types[1] = (bot <= 2).then_some(bot);
    let mut bra = if not_bra { 3 } else { types[2].unwrap_or(3) };
    let mut shorts = if not_bra && not_shorts { 3 } else { types[3].unwrap_or(3) };
    if shorts != 0 && shorts != 2 && refs[2] {
        if bra == 0 { shorts = 0; }
        else if bra == 1 && shorts == 3 { shorts = 1; }
    }
    if bra != 0 && bra != 2 && refs[3] {
        if shorts == 0 { bra = 0; }
        else if shorts == 1 && bra == 3 { bra = 1; }
    }
    types[2] = (bra <= 2).then_some(bra);
    types[3] = (shorts <= 2).then_some(shorts);
    types
}

/// Whether the top, bottom, bra and shorts prefabs each carry the other garment's node (`AddClothesStateKind`).
/// **Each garment reads its whole bundle** (KKS `co_top_00` is 1.1 GB, and the memo over it CRCs all of it), so a
/// background caller gives way between garments: `Err` when a foreground open is waiting, and nothing half-made is
/// kept (2026-12-22: the reader's clothing-rules warm-up held the original-card lock through all four, and the card
/// the user clicked next waited 1.9–2.4 s before its open began -- 拾光, 兔田佩克拉).
pub(crate) fn selected_clothes_reference_flags(
    game_root: &Path, selected: &[SelectedClothes],
) -> Result<[bool; 4], String> {
    let mut flags = [false; 4];
    for (kind, flag) in flags.iter_mut().enumerate() {
        check_preempted()?;
        let Some((entry, _, zip_path)) = selected[kind].as_ref() else { continue };
        if is_dummy_part(&entry.main_data, Some(&entry.name)) { continue; }
        let zip = entry.extra.get("__zip").map(PathBuf::from).or_else(|| zip_path.clone());
        let Some(bytes) = accessory_bundle_bytes(game_root, zip.as_deref(), entry) else { continue };
        let nodes = crate::unity::prefab_node_names(&bytes, &entry.main_data);
        let wanted = if kind == 0 || kind == 2 { "n_bot_a" } else { "n_top_a" };
        *flag = nodes.contains(wanted);
    }
    Ok(flags)
}

pub(crate) fn meshes_for_entry(
    game_root: &Path,
    zip: Option<&Path>,
    entry: &ListEntry,
) -> (Vec<ExtractedMesh>, Option<crate::pose::Skeleton>) {let _spot=crate::profile::spot("meshes_for_entry");
    meshes_for_entry_shake(game_root, zip, entry, true)
}

/// Foreground opens in progress (the reader opening the card the user asked for).
pub(crate) static FOREGROUND_OPENS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
thread_local! { static BACKGROUND_OPEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// Marks this thread's opens as background work (the reader's clothing variant warm-up) that yields to foreground opens.
pub(crate) fn set_thread_background(on: bool) { BACKGROUND_OPEN.with(|b| b.set(on)); }
pub(crate) fn thread_is_background() -> bool { BACKGROUND_OPEN.with(|b| b.get()) }
/// Counts a foreground open while alive (no-op on a background thread).
pub(crate) struct ForegroundOpen(bool);
impl ForegroundOpen { pub(crate) fn begin() -> Self { let fg = !thread_is_background(); if fg { FOREGROUND_OPENS.fetch_add(1, std::sync::atomic::Ordering::SeqCst); } Self(fg) } }
impl Drop for ForegroundOpen { fn drop(&mut self) { if self.0 { FOREGROUND_OPENS.fetch_sub(1, std::sync::atomic::Ordering::SeqCst); } } }
/// A background open gives up at its next stage boundary while a foreground open waits: it holds the process-wide
/// card pack mount, and the card the user asked for must not queue behind a speculative build.
pub(crate) fn check_preempted() -> Result<(), String> {
    if thread_is_background() && FOREGROUND_OPENS.load(std::sync::atomic::Ordering::SeqCst) > 0 { Err("background open preempted by a foreground open".into()) } else { Ok(()) }
}

pub(crate) type EntryMeshes = (Vec<ExtractedMesh>, Option<crate::pose::Skeleton>);
/// One prefetched item: filled by a helper thread, waited for by the extraction that asks for the same memo key.
pub(crate) type PrefetchSlot = std::sync::Arc<(std::sync::Mutex<Option<Option<EntryMeshes>>>, std::sync::Condvar)>;
/// The memo keys (as `entry_memo_keys` gives them) the helper worked out for its item, set before it extracts.
pub(crate) type PrefetchKeys = std::sync::Arc<std::sync::OnceLock<(String, String)>>;
// The prefetched items of the extraction running on this thread (cards opening at once each keep their own), by
// `prefetch_item_id`: the item, not its memo key -- working the key out reads the item's bundle, which is the
// helper's job (see `prefetch_entries_with`).
thread_local! { static ENTRY_PREFETCH: std::cell::RefCell<Option<std::collections::HashMap<String, (PrefetchSlot, PrefetchKeys)>>> = const { std::cell::RefCell::new(None) }; }

/// Which item a prefetch slot is for: everything the asker passes to `meshes_for_entry_shake` that names it. The
/// rest of its memo key (states, pack, references) is the same on the helper, which runs with the asker's switches;
/// the asker still compares the helper's keys with its own before taking the result.
fn prefetch_item_id(zip: Option<&Path>, entry: &ListEntry, shake: bool) -> String {
    format!("{zip:?}|{}|{}|{}|shake={shake}", entry.main_ab, entry.main_data, entry.category_no)
}
thread_local! { static PREFETCH_WORKER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

/// (in-process memo key, disk cache key; empty when the entry has no source to key on) of an entry's meshes.
/// Garment states enter as the visibility of the state nodes the entry's prefab has (STATE_NODES), once an
/// extraction of it named them: a conversion opens every outfit in six garment states, and most items look the same
/// in all of them. Before that, as the states themselves.
pub(crate) fn entry_memo_key_for(game_root: &Path, zip: Option<&Path>, entry: &ListEntry, shake_enabled: bool) -> (String, String) {
    let base_sql_key = entry_sql_key(game_root, zip, entry);
    let (base, states) = entry_state_base(game_root, zip, entry, shake_enabled, &base_sql_key);
    let states = entry_state_sig(&base, entry.category_no, states);
    // statefilter=2: a mesh drawn from several garment-state GameObjects is kept while any of them shows, and in the
    // all-states form carries only the state nodes common to them (2026-12-01). A stored prefab of the earlier rule
    // marked such a mesh with one GameObject's nodes and hid it (C034's pantyhose kept disappearing from its OK card:
    // the conversion replayed D:\KoikatuSunshinezz's stored all-states prefab). Only these prefab rows go stale; the
    // zipmod catalogue (CACHE_VER) stays warm.
    let sql_key = if base_sql_key.is_empty() { String::new() } else { format!("{base_sql_key}|statefilter=2|shake={shake_enabled}|{states}|dynamicfix={}|references={}",
        crate::dbone::dynamic_bones_fix_enabled(game_root), crate::unity::references::current_signature(game_root)) };
    (format!("{base}|{states}"), sql_key)
}

/// Everything an entry's meshes depend on except the garment states (the key of its STATE_NODES), and the states.
fn entry_state_base(game_root: &Path, zip: Option<&Path>, entry: &ListEntry, shake_enabled: bool, base_sql_key: &str) -> (String, [u8; 9]) {
    (format!("{base_sql_key}|{}|{}|{}|{}|shake={shake_enabled}|dynamicfix={}|references={}|pack={}",
        zip.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(), entry.main_ab, entry.main_data, entry.category_no,
        crate::dbone::dynamic_bones_fix_enabled(game_root), crate::unity::references::current_signature(game_root),
        crate::oklib::mounted_pack_identity()), crate::unity::clothes_states())
}

/// State nodes of an entry's prefab (collect_state_nodes), by entry_state_base. Shared by the threads of an open (the
/// entry prefetch helpers learn them too); the base names the source and the mounted pack, so it holds across opens.
static STATE_NODES: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<String, std::sync::Arc<Vec<(String, Option<i32>)>>>>> =
    std::sync::LazyLock::new(Default::default);

fn entry_state_sig(base: &str, category: i32, states: [u8; 9]) -> String {
    if crate::unity::all_clothes_states() { return "allstates".into(); }
    let nodes = STATE_NODES.lock().unwrap_or_else(|e| e.into_inner()).get(base).cloned();
    match nodes {
        Some(nodes) => format!("nodes={}", nodes.iter().map(|(name, cc)| match crate::unity::clothes_state_node_visible(name, &states, *cc) {
            Some(true) => '1', Some(false) => '0', None => '-' }).collect::<String>()),
        None => unlearned_state_sig(category, states),
    }
}

/// The states part of an entry's key before an extraction named the prefab's state nodes.
fn unlearned_state_sig(category: i32, states: [u8; 9]) -> String {
    if crate::unity::all_clothes_states() { return "allstates".into(); }
    format!("{}|{states:?}", entry_prefab_variant_key(category, true, states))
}

/// The entry's memo key now and as it was before its state nodes were learned: an entry prefetch keyed before a helper
/// learned them is still this extraction's (the same states).
pub(crate) fn entry_memo_keys(game_root: &Path, zip: Option<&Path>, entry: &ListEntry, shake_enabled: bool) -> (String, String) {
    let base_sql_key = entry_sql_key(game_root, zip, entry);
    let (base, states) = entry_state_base(game_root, zip, entry, shake_enabled, &base_sql_key);
    (format!("{base}|{}", entry_state_sig(&base, entry.category_no, states)), format!("{base}|{}", unlearned_state_sig(entry.category_no, states)))
}

/// Records the state nodes an extraction of the entry looked at (see entry_memo_key_for).
fn learn_state_nodes(game_root: &Path, zip: Option<&Path>, entry: &ListEntry, shake_enabled: bool, nodes: Vec<(String, Option<i32>)>) {
    let base_sql_key = entry_sql_key(game_root, zip, entry);
    if base_sql_key.is_empty() { return; }
    let (base, _) = entry_state_base(game_root, zip, entry, shake_enabled, &base_sql_key);
    let mut map = STATE_NODES.lock().unwrap_or_else(|e| e.into_inner());
    if map.len() > 200_000 { map.clear(); }
    map.entry(base).or_insert_with(|| std::sync::Arc::new(nodes));
}

/// Starts extracting the items a card's hair, accessory and clothing passes are about to ask for, each on a helper
/// thread with this thread's clothes states and switches. The passes stay sequential and in order; an item's
/// `meshes_for_entry_shake` then takes the helper's result (waiting if it is still running) when its memo key is the
/// one predicted, and extracts itself otherwise. A wrong prediction only costs the helper's work.
pub(crate) fn prefetch_entries(game_root: &Path, items: Vec<(Option<PathBuf>, ListEntry, bool)>) {
    prefetch_entries_with(game_root, items, std::env::var_os("OK_BG_PREFETCH").is_some())
}

/// **The items of the largest archive second, not wherever the passes ask for them** (2026-12-22). Reading a 129 MB
/// accessory pack's object tables and naming its bones takes over a second for two meshes, however few items it has; it
/// was eighteenth in 秋无际's queue, so it began half a second in and her open's own thread then stood waiting for it.
/// The first group stays first: the head, which is asked for at once. The others keep the order they are asked in.
fn largest_archive_early<G>(mut groups: Vec<G>, archive_bytes: impl Fn(&G) -> u64) -> Vec<G> {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *OFF.get_or_init(|| std::env::var_os("OK_PREFETCH_IN_ORDER").is_some()) { return groups; }
    let sizes: Vec<u64> = groups.iter().map(&archive_bytes).collect();
    let Some((at, _)) = sizes.iter().enumerate().filter(|(_, s)| **s >= 64 << 20).max_by_key(|(i, s)| (**s, std::cmp::Reverse(*i))) else { return groups };
    if at > 1 { let group = groups.remove(at); groups.insert(1, group); }
    groups
}

/// `prefetch_entries`; `background_helpers`: a background open gets helpers too (`OK_BG_PREFETCH=1`).
fn prefetch_entries_with(game_root: &Path, items: Vec<(Option<PathBuf>, ListEntry, bool)>, background_helpers: bool) {
    clear_entry_prefetch();
    if crate::material_editor::maker_renderer_defaults_requested() {
        return;
    }
    if items.is_empty() || std::env::var_os("OK_NO_ENTRY_PREFETCH").is_some() { return; }
    // **A background open gets no helpers** (2026-12-22). It is speculative and nobody waits for it -- but when the
    // user clicks the next card it must get out of the way, and it can only leave once its helpers have handed back
    // what they hold (they read through this open's view, so they cannot be cut loose). An item in flight cannot be
    // stopped: 拾光 waited 2.4 s for two big bundles a preempted clothing warm-up's helpers were decoding. Without
    // helpers the background open leaves at its own next check. `OK_BG_PREFETCH=1` gives it helpers again.
    if thread_is_background() && !background_helpers { return; }
    let states = crate::unity::clothes_states();
    let requested = crate::unity::requested_clothes_states();
    let switches = crate::profile::snapshot();
    // **No memo key is worked out here** (2026-12-22). Naming an item's memo key means finding which source holds its
    // prefab, which reads -- and inflates out of its zipmod -- the item's bundle. Done here, item by item, before any
    // helper started, that was 150–840 ms on the open's own thread of every heavy card (ai_内衣 626 ms for 12
    // zipmod bundles), and the helper then read each bundle again. Now each helper works out its own items' keys,
    // in parallel and right before it extracts them from the bundle it just read; the open's thread, asking for the
    // same key later, waits for that answer (`entry_sql_key`, shared through the open's mesh table).
    // `OK_PREFETCH_KEYS_FIRST=1` works the keys out here first again (to compare).
    if std::env::var_os("OK_PREFETCH_KEYS_FIRST").is_some() {
        for (zip, entry, shake) in &items { let _ = entry_memo_key_for(game_root, zip.as_deref(), entry, *shake); }
    }
    // What this view's opens already hold (a conversion opens every outfit): the helper skips those items.
    let known: std::sync::Arc<std::collections::HashSet<String>> =
        std::sync::Arc::new(ENTRY_MEMO.with(|m| m.borrow().keys().cloned().collect()));
    let mut jobs = Vec::new();
    {
        ENTRY_PREFETCH.with(|cell| { let mut store = cell.borrow_mut();
        let store = store.get_or_insert_with(std::collections::HashMap::new);
        for (zip, entry, shake) in items {
            if entry.main_data.is_empty() || entry.main_data.eq_ignore_ascii_case("p_dummy") { continue; }
            let id = prefetch_item_id(zip.as_deref(), &entry, shake);
            if store.contains_key(&id) { continue; }
            let (slot, keys): (PrefetchSlot, PrefetchKeys) = Default::default();
            // A garment's pictures are decoded after its meshes are handed over: a slot of their own, so the open waits
            // for that work too before it ends (`clear_entry_prefetch`).
            let pictures: Option<PrefetchSlot> = is_garment(&entry).then(Default::default);
            if let Some(p) = &pictures { store.insert(format!("pictures|{id}"), (p.clone(), Default::default())); }
            store.insert(id, (slot.clone(), keys.clone()));
            jobs.push((slot, keys, zip, entry, shake, pictures));
        }
        });
    }
    // One helper per source bundle, its items in order: parsed bundles are cached per thread, so items of one large
    // pack spread over the pool each decompressed and kept their own copy (one card reached 20+ GB that way).
    let mut groups: Vec<((Option<PathBuf>, String), Vec<_>)> = Vec::new();
    for job in jobs {
        let source = (job.2.clone(), job.3.main_ab.to_ascii_lowercase());
        match groups.iter_mut().find(|(s, _)| *s == source) { Some((_, g)) => g.push(job), None => groups.push((source, vec![job])) }
    }
    // A few helpers take the groups in order (the order the passes ask for them): one per group at once parsed every
    // source bundle of the card together. Each helper drops what it parsed once a group's items are handed over.
    // A group of more than two items goes to two helpers, half each: the bundle is parsed twice at most, and a card
    // whose clothes all sit in one pack no longer waits for one helper to decode them one after another.
    let groups: Vec<Vec<_>> = groups.into_iter().flat_map(|(_, mut g)| {
        if g.len() <= 2 { return vec![g]; }
        let rest = g.split_off(g.len().div_ceil(2));
        vec![g, rest]
    }).collect();
    let groups = largest_archive_early(groups, |g| g.first().and_then(|j| j.2.as_ref()).and_then(|z| std::fs::metadata(z).ok()).map_or(0, |m| m.len()));
    let queue = std::sync::Arc::new(std::sync::Mutex::new(groups.into_iter().collect::<std::collections::VecDeque<_>>()));
    // **At most half the pool** (2026-12-22). Each helper holds a pool thread for a whole item (hundreds of ms), and
    // the pool is eight threads (MAX_THREADS, the user's rule): with eight helpers every parallel step the open's own
    // thread ran meanwhile -- texture decodes, `slot colour (par)`, `alpha verdicts (par)` -- queued behind them, and
    // 秋无际's hair gloss, 14 ms alone, waited 640–800 ms for a pool thread. Helpers as threads of their own were
    // ~230 ms faster still on that card, but go past the eight threads an ok tool may take. `OK_PREFETCH_HELPERS=N`
    // overrides the count (to compare).
    let cap = prefetch_helper_cap(rayon::current_num_threads(),
        std::env::var("OK_PREFETCH_HELPERS").ok().and_then(|v| v.parse::<usize>().ok()));
    let helpers = queue.lock().unwrap_or_else(|e| e.into_inner()).len().min(cap);
    // This open's mesh table (`OpenMeshShare`): on this thread until `clear_entry_prefetch`, on each helper while it runs.
    let share = (helpers > 0).then(begin_open_mesh_share);
    if profile_enabled() { let sizes: Vec<usize> = queue.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|g| g.len()).collect(); crate::profile::line(format!("ok-extract: PROFILE prefetch {} groups {sizes:?} items, {helpers} helpers", sizes.len())); }
    // **A background open's helpers are background work too.** They ran on the shared pool with the flag of the
    // thread they landed on (never set), so a foreground open preempted the background open's own thread and left its
    // helpers decoding every group they had -- and that thread then sat in `clear_entry_prefetch` waiting for them,
    // holding the card pack mount, while the foreground's own helpers queued behind them on the same pool. The card the
    // user clicked ran with no prefetch help and every stage came out slower: 秋无际 opened in 10.0 s right after a
    // clothing warm-up gave way, against 1.3 s for the same open alone (2026-12-22). Now a helper of a background
    // open stops taking items once a foreground open waits; an item it does not take is answered "not prefetched"
    // and its asker decodes it (or gives up at its own next check).
    let background = thread_is_background();
    for _ in 0..helpers {
        let (game_root, switches, queue, share, known) = (game_root.to_path_buf(), switches.clone(), queue.clone(), share.clone(), known.clone());
        let pack = crate::oklib::current_pack_scope();
        rayon::spawn(move || {
            // The asking open's card pack (cards opening at once each read their own).
            let _pack = crate::oklib::enter_pack_scope(pack);
            let _share = MeshShareScope::enter(share);
            let _switches = crate::profile::scope(&switches);
            let _requested = crate::unity::request_clothes_states(requested);
            let _states = crate::unity::set_session_clothes_states(states);
            // The pool thread's own flag back afterwards: the next job it runs may be a foreground open's.
            let was_background = thread_is_background();
            set_thread_background(background);
            loop {
                let Some(group) = queue.lock().unwrap_or_else(|e| e.into_inner()).pop_front() else { break };
                for (slot, keys, zip, entry, shake, pictures) in group {
                    let hand_over = |slot: &PrefetchSlot, result| {
                        *slot.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(result);
                        slot.1.notify_all();
                    };
                    if check_preempted().is_err() {
                        hand_over(&slot, None);
                        if let Some(p) = &pictures { hand_over(p, None); }
                        continue;
                    }
                    PREFETCH_WORKER.with(|w| w.set(true));
                    // The keys this result is made under: the asker takes it only if they are its own.
                    let (mine, unlearned) = entry_memo_keys(&game_root, zip.as_deref(), &entry, shake);
                    let held = known.contains(&mine) || known.contains(&unlearned);
                    let _ = keys.set((mine, unlearned));
                    let t_item = std::time::Instant::now();
                    let result = (!held).then(|| std::panic::catch_unwind(std::panic::AssertUnwindSafe(||
                        meshes_for_entry_shake(&game_root, zip.as_deref(), &entry, shake))).ok()).flatten();
                    // (not while a card pack is recorded: the pack keeps the queries the open itself runs)
                    let extra = pictures.is_some() && !crate::oklib::recording_card_pack();
                    if extra { let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| prefetch_garment_facts(&game_root, zip.as_deref(), &entry))); }
                    PREFETCH_WORKER.with(|w| w.set(false));
                    if profile_enabled() { crate::profile::line(format!("ok-extract: PROFILE prefetch item {} {} {:.1}ms", entry.main_ab, entry.main_data, t_item.elapsed().as_secs_f64() * 1e3)); }
                    hand_over(&slot, result);
                    if let Some(p) = &pictures {
                        if extra && check_preempted().is_ok() {
                            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::okstrict::ahead(|| prefetch_garment_textures(&game_root, &entry))));
                        }
                        hand_over(p, None);
                    }
                }
                // Recording a card pack keeps every cache as it was (the pack records the queries that run).
                if !crate::oklib::recording_card_pack() { crate::unity::release_thread_bundle_cache(); }
            }
            set_thread_background(was_background);
        });
    }
}

/// **Meshes one open decodes, shared by that open's threads** (2026-12-21). An open's prefetch helper and the open's
/// own thread can each need the same prefab of the same bundle at once -- a mod head is both the head list entry the
/// helpers prefetch and the head `base_bundles_stage` reads (031: `jq_lty_lv4_head_00`, 18 meshes, about 1.7 s, decoded
/// twice, in parallel, on every cold open). `ParsedBundle` is not `Sync` (RefCell caches), so the two hold separate
/// instances; what they can share is each decoded mesh, keyed by the bundle's identity and the mesh's path id.
///
/// Rules: the first thread to ask for a mesh claims it and decodes; a thread that finds it claimed waits for it --
/// **only after publishing everything it claimed itself**, so two threads can never wait on each other. A claimant that
/// fails or panics leaves the slot "not kept" (its `MeshClaim` drop) and the waiter decodes for itself. A decoded mesh
/// is kept only while someone is waiting for it, and dropped when the last waiter took it, so the table does not hold
/// a second copy of every mesh the open decoded.
///
/// Lifetime: the table is made by `prefetch_entries` (no prefetch, no second thread to share with), installed on the
/// open's thread and on each helper while it runs, and dropped by `clear_entry_prefetch` once the helpers are done --
/// i.e. it lives exactly as long as the open's prefetch. Nothing is process-wide; the next open makes a new table.
pub(crate) struct OpenMeshShare {
    slots: std::sync::Mutex<std::collections::HashMap<(u64, i64), MeshSlot>>,
    /// This open's entry keys (`entry_sql_key`): the first thread to ask works one out, the others wait for it.
    sql_keys: std::sync::Mutex<std::collections::HashMap<String, std::sync::Arc<std::sync::OnceLock<String>>>>,
    /// What the helpers learned of each garment besides its meshes (`GarmentFacts`).
    garments: std::sync::Mutex<std::collections::HashMap<String, std::sync::Arc<GarmentFacts>>>,
    /// The parsed files of the bundles this open reads (`unity::SharedFiles`).
    pub(crate) files: crate::unity::OpenFiles,
}
pub(crate) type MeshSlot = std::sync::Arc<(std::sync::Mutex<MeshSlotState>, std::sync::Condvar)>;
pub(crate) struct MeshSlotState { phase: MeshPhase, waiters: usize }
enum MeshPhase { Pending, Ready(std::sync::Arc<ExtractedMesh>), NotKept }
thread_local! { static OPEN_MESH_SHARE: std::cell::RefCell<Option<std::sync::Arc<OpenMeshShare>>> = const { std::cell::RefCell::new(None) }; }

/// A new, empty mesh table for the open on this thread, installed here (replacing any other); `clear_entry_prefetch`
/// drops it.
fn begin_open_mesh_share() -> std::sync::Arc<OpenMeshShare> {
    let share = std::sync::Arc::new(OpenMeshShare::new());
    OPEN_MESH_SHARE.with(|c| *c.borrow_mut() = Some(share.clone()));
    share
}

/// The mesh table of the open running on this thread, if it has one.
pub(crate) fn open_mesh_share() -> Option<std::sync::Arc<OpenMeshShare>> { OPEN_MESH_SHARE.with(|c| c.borrow().clone()) }
/// Installs `share` on this thread until dropped (then puts back what was there).
pub(crate) struct MeshShareScope(Option<std::sync::Arc<OpenMeshShare>>);
impl MeshShareScope {
    pub(crate) fn enter(share: Option<std::sync::Arc<OpenMeshShare>>) -> Self { Self(OPEN_MESH_SHARE.with(|c| c.replace(share))) }
}
impl Drop for MeshShareScope { fn drop(&mut self) { let prev = self.0.take(); OPEN_MESH_SHARE.with(|c| *c.borrow_mut() = prev); } }

impl OpenMeshShare {
    fn new() -> Self { Self { slots: Default::default(), sql_keys: Default::default(), garments: Default::default(), files: Default::default() } }
    /// Claims every id of `bundle` nobody has asked for yet (the caller decodes and publishes them) and hands back the
    /// slots of the others, registered as waited for.
    pub(crate) fn claim(&self, bundle: u64, ids: &[i64]) -> (MeshClaim, Vec<(i64, MeshSlot)>) {
        let mut slots = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        let (mut mine, mut theirs) = (Vec::new(), Vec::new());
        for &id in ids {
            match slots.get(&(bundle, id)) {
                Some(slot) => {
                    let mut st = slot.0.lock().unwrap_or_else(|e| e.into_inner());
                    if !matches!(st.phase, MeshPhase::NotKept) { st.waiters += 1; }
                    drop(st);
                    theirs.push((id, slot.clone()));
                }
                None => {
                    let slot: MeshSlot = std::sync::Arc::new((std::sync::Mutex::new(MeshSlotState { phase: MeshPhase::Pending, waiters: 0 }), std::sync::Condvar::new()));
                    slots.insert((bundle, id), slot.clone());
                    mine.push((id, slot));
                }
            }
        }
        (MeshClaim { slots: mine }, theirs)
    }
}

/// The meshes a thread claimed. Publish them once decoded; any left unpublished (an error, a panic) are marked not kept
/// when this is dropped, so their waiters decode for themselves instead of waiting forever.
pub(crate) struct MeshClaim { slots: Vec<(i64, MeshSlot)> }
impl MeshClaim {
    pub(crate) fn ids(&self) -> Vec<i64> { self.slots.iter().map(|(id, _)| *id).collect() }
    /// Hands each claimed mesh to its waiters (`get` is asked only for a mesh somebody waits for).
    pub(crate) fn publish(&mut self, get: impl Fn(i64) -> Option<ExtractedMesh>) {
        for (id, slot) in self.slots.drain(..) {
            let mut st = slot.0.lock().unwrap_or_else(|e| e.into_inner());
            st.phase = match (st.waiters > 0).then(|| get(id)).flatten() { Some(m) => MeshPhase::Ready(std::sync::Arc::new(m)), None => MeshPhase::NotKept };
            drop(st);
            slot.1.notify_all();
        }
    }
}
impl Drop for MeshClaim {
    fn drop(&mut self) {
        for (_, slot) in self.slots.drain(..) {
            slot.0.lock().unwrap_or_else(|e| e.into_inner()).phase = MeshPhase::NotKept;
            slot.1.notify_all();
        }
    }
}

/// Waits for a mesh another thread of this open claimed. None: it was not kept (failed, panicked, or nobody waited
/// when it was published) -- decode it yourself.
pub(crate) fn wait_mesh(slot: &MeshSlot) -> Option<std::sync::Arc<ExtractedMesh>> {
    let mut st = slot.0.lock().unwrap_or_else(|e| e.into_inner());
    while matches!(st.phase, MeshPhase::Pending) { st = slot.1.wait(st).unwrap_or_else(|e| e.into_inner()); }
    let MeshPhase::Ready(m) = &st.phase else { return None };
    let m = m.clone();
    st.waiters = st.waiters.saturating_sub(1);
    if st.waiters == 0 { st.phase = MeshPhase::NotKept; }
    Some(m)
}

/// Prefetch helpers working at once on one card's items: as fast as one helper per group on the 10-card check
/// (every source bundle of a card parsed at once), with about a quarter less memory per card.
pub(crate) const PREFETCH_HELPERS: usize = 8;

/// How many prefetch helpers an open may run on a pool of `pool` threads: half of it (at least one, at most
/// `PREFETCH_HELPERS`), or `asked` when set (`OK_PREFETCH_HELPERS`). See `prefetch_entries_with`.
fn prefetch_helper_cap(pool: usize, asked: Option<usize>) -> usize {
    asked.filter(|n| *n > 0).unwrap_or_else(|| (pool / 2).clamp(1, PREFETCH_HELPERS))
}

pub(crate) struct PrefetchGuard;
impl Drop for PrefetchGuard { fn drop(&mut self) { clear_entry_prefetch(); } }

/// Drops prefetched items nobody asked for (end of an extraction), after their helpers finish: a helper must not
/// outlive the extraction's card pack mount (the next card's pack would answer its reads).
pub(crate) fn clear_entry_prefetch() {
    let slots = ENTRY_PREFETCH.with(|cell| cell.borrow_mut().take());
    for (slot, _) in slots.into_iter().flat_map(|s| s.into_values()) {
        let mut done = slot.0.lock().unwrap_or_else(|e| e.into_inner());
        while done.is_none() { done = slot.1.wait(done).unwrap_or_else(|e| e.into_inner()); }
    }
    // The helpers are done: this open's mesh table goes with them (the next open makes its own).
    OPEN_MESH_SHARE.with(|c| c.borrow_mut().take());
}

pub(crate) fn meshes_for_entry_shake(
    game_root: &Path,
    zip: Option<&Path>,
    entry: &ListEntry,
    shake_enabled: bool,
) -> (Vec<ExtractedMesh>, Option<crate::pose::Skeleton>) {
    use crate::memosnap::{MESH,active,get,put};
    // Recorded into / replayed from the card (OK_CARD_MEMO=mesh), under the in-process memo's key.
    if !active(MESH) || crate::material_editor::maker_renderer_defaults_requested() {
        return meshes_for_entry_shake_memo(game_root, zip, entry, shake_enabled);
    }
    let (memo_key, _) = entry_memo_key_for(game_root, zip, entry, shake_enabled);
    if let Some(bytes) = get(MESH, memo_key.as_bytes()) {
        if let Ok(hit) = bincode::deserialize::<EntryMeshes>(&bytes) { return hit; }
    }
    let result = meshes_for_entry_shake_memo(game_root, zip, entry, shake_enabled);
    put(MESH, memo_key.as_bytes(), || bincode::serialize(&result).ok());
    result
}

pub(crate) fn meshes_for_entry_shake_memo(
    game_root: &Path,
    zip: Option<&Path>,
    entry: &ListEntry,
    shake_enabled: bool,
) -> (Vec<ExtractedMesh>, Option<crate::pose::Skeleton>) {
    // Prefab geometry cached by preview opens omits the Unity component defaults used by Maker.
    if crate::material_editor::maker_renderer_defaults_requested() {
        return meshes_for_entry_inner(game_root, zip, entry, shake_enabled);
    }
    let (memo_key, _) = entry_memo_key_for(game_root, zip, entry, shake_enabled);
    if let Some(hit) = ENTRY_MEMO.with(|m| m.borrow().get(&memo_key).cloned()) {
        return hit;
    }
    if !PREFETCH_WORKER.with(|w| w.get()) {
        let id = prefetch_item_id(zip, entry, shake_enabled);
        let slot = ENTRY_PREFETCH.with(|cell| cell.borrow_mut().as_mut().and_then(|s| s.remove(&id)));
        let _prefetch_spot = crate::profile::spot(if slot.is_some() { "prefetch hit (wait)" } else { "prefetch miss" });
        if slot.is_none() && profile_enabled() && !entry.main_data.is_empty() {
            let ids: Vec<String> = ENTRY_PREFETCH.with(|cell| cell.borrow().as_ref().map(|s| s.keys().cloned().collect()).unwrap_or_default());
            let near = ids.iter().find(|k| k.contains(&entry.main_data)).cloned().unwrap_or_default();
            eprintln!("ok-extract: prefetch miss {} {} zip={:?} shake={shake_enabled}\n  id  ={id}\n  near={near}", entry.main_ab, entry.main_data, zip);
        }
        if let Some((slot, keys)) = slot {
            let mut done = slot.0.lock().unwrap_or_else(|e| e.into_inner());
            while done.is_none() { done = slot.1.wait(done).unwrap_or_else(|e| e.into_inner()); }
            // Only a result made under this thread's own key may stand in for its extraction.
            let unlearned = entry_memo_keys(game_root, zip, entry, shake_enabled).1;
            let same = keys.get().is_some_and(|(m, u)| [m, u].iter().any(|k| **k == memo_key || **k == unlearned));
            if !same {
                if profile_enabled() { crate::profile::line(format!("ok-extract: PROFILE prefetch key differs {} {}\n  asked {memo_key}\n  made  {:?}", entry.main_ab, entry.main_data, keys.get())); }
                done.take();
            }
            // Handed over as is: copying the meshes (texture bytes included, tens of MB) into this thread's memo
            // cost more than the extraction saved when an extraction asks for an item once. Within a view that is
            // opened again (a conversion opens every outfit, extract_session keeps the memo) it is asked again:
            // there the copy is kept, or every outfit extracted the prefetched items anew.
            if let Some(Some(hit)) = done.take() {
                if !crate::oklib::mounted_pack_identity().is_empty() {
                    // The helper's extraction named the prefab's state nodes: the other garment states ask under that key.
                    let learned = entry_memo_key_for(game_root, zip, entry, shake_enabled).0;
                    ENTRY_MEMO.with(|m| m.borrow_mut().insert(learned, hit.clone()));
                }
                return hit;
            }
        }
    }
    let (_, sql_key) = entry_memo_key_for(game_root, zip, entry, shake_enabled);
    if let Some(hit) = crate::sqlcache::load_prefab(game_root, &sql_key, &entry.main_data) {
        ENTRY_MEMO.with(|m| m.borrow_mut().insert(memo_key, hit.clone()));
        return hit;
    }
    let t0 = Instant::now();
    let (result, nodes) = crate::unity::collect_state_nodes(|| meshes_for_entry_inner(game_root, zip, entry, shake_enabled));
    learn_state_nodes(game_root, zip, entry, shake_enabled, nodes);
    profile_tick(
        &format!(
            "meshes_for_entry {} {} n={}",
            entry.main_ab,
            entry.main_data,
            result.0.len()
        ),
        t0,
    );
    if !result.0.is_empty() && !sql_key.is_empty() && !entry.main_data.is_empty() {
        crate::sqlcache::store_prefab(
            game_root,
            &sql_key,
            &entry.main_data,
            &result.0,
            result.1.as_ref(),
        );
        // A helper thread's memo would only grow (it hands its result over instead).
        if !PREFETCH_WORKER.with(|w| w.get()) {
            let learned = entry_memo_key_for(game_root, zip, entry, shake_enabled).0;
            ENTRY_MEMO.with(|m| m.borrow_mut().insert(learned, result.clone()));
        }
    }
    result
}

pub(crate) fn meshes_for_entry_inner(
    game_root: &Path,
    zip: Option<&Path>,
    entry: &ListEntry,
    shake_enabled: bool,
) -> (Vec<ExtractedMesh>, Option<crate::pose::Skeleton>) {
    if entry.main_data.eq_ignore_ascii_case("p_dummy") {
        return (Vec::new(), None);
    }
    // The four segments of one item: fetch the bytes, decode them into meshes, hang dynamic bones, copy the kept
    // meshes out. Non-overlapping and summed over threads, so read them at `RAYON_NUM_THREADS=1` (`segment`'s own
    // comment says why). 11-18: an OK card's time is none of these — it is the texture restore under the decode.
    let zip_bytes = {
        let _seg = crate::unity::segment("item bytes");
        accessory_bundle_source(game_root, zip, entry)
            .and_then(|(bytes,source)|source.map(|source|(source,bytes)))
    };
    if let Some((source_zip,b)) = zip_bytes {
        {
            let (mut meshes, mut skel) = if entry.main_data.is_empty() {
                (Vec::new(), None)
            } else {
                let _seg = crate::unity::segment("item decode");
                crate::unity::meshes_skel_for_maindata_ref_with_category(&b, &entry.main_data, entry.category_no)
            };
            // ChaControl.ChangeHairNoAsync: hiPoly runs ChangeShakeHair
            // (DynamicBone on). Only !hiPoly && kind==1 disables it.
            {
                let _seg = crate::unity::segment("item dbones");
                hang_part_dynamic_bones(game_root, Some(&source_zip), &b, &mut meshes, skel.as_mut(),
                    matches!(entry.category_no, 101..=112) || role_for_category(entry.category_no, "").starts_with("clothes") || role_for_category(entry.category_no, "").contains("acc"), shake_enabled);
            }
            let _seg_copy = crate::unity::segment("item copy");
            let kept: Vec<_> = meshes
                .iter()
                .filter(|m| !is_dummy_part(&m.name, Some(&entry.name)))
                .cloned()
                .collect();
            drop(_seg_copy);
            if kept.is_empty() {
                eprintln!(
                    "ok-extract: zip bundle parsed but 0 meshes ab={} data={} raw={}",
                    entry.main_ab,
                    entry.main_data,
                    meshes.len()
                );
                for m in &meshes {
                    eprintln!(
                        "ok-extract:   drop {} dummy={}",
                        m.name,
                        is_dummy_part(&m.name, Some(&entry.name))
                    );
                }
            } else {
                return (kept, skel);
            }
        }
    }
    if entry.main_ab.is_empty() {
        return (Vec::new(), None);
    }
    let path = game_root.join("abdata").join(&entry.main_ab);
    // An OK card has no game tree: `gamefs::read_source` serves this from the mounted pack or the library, so this
    // is **the** path an OK card's items take, and the segments below are where one item's 200 ms goes.
    let read = {
        let _seg = crate::unity::segment("item read_source");
        crate::gamefs::read_source(&path)
    };
    let Ok(bytes) = read else {
        return (Vec::new(), None);
    };
    let (mut meshes, mut skel) = if !entry.main_data.is_empty() {
        let _seg = crate::unity::segment("item decode");
        crate::unity::meshes_skel_for_maindata_ref_with_category(&bytes, &entry.main_data, entry.category_no)
    } else {
        let _seg = crate::unity::segment("item decode_all");
        let (m, _, s) = crate::unity::parse_bundle_ref(&bytes).decode_all();
        (m, s)
    };
    {
        let _seg = crate::unity::segment("item dbones");
        hang_part_dynamic_bones(game_root, None, &bytes, &mut meshes, skel.as_mut(),
            matches!(entry.category_no, 101..=112) || role_for_category(entry.category_no, "").starts_with("clothes") || role_for_category(entry.category_no, "").contains("acc"), shake_enabled);
    }
    let _seg_filter = crate::unity::segment("item filter");
    let meshes: Vec<_> = meshes
        .into_iter()
        .filter(|m| !is_dummy_part(&m.name, Some(&entry.name)))
        .collect();
    drop(_seg_filter);
    if !meshes.is_empty() {
        return (meshes, skel);
    }
    (meshes_for_maindata(bytes, &entry.main_data), skel)
}

pub(crate) fn hang_part_dynamic_bones(
    game_root: &Path,
    source_zip:Option<&Path>,
    bytes: &crate::unity::SourceBytes,
    meshes: &mut [ExtractedMesh],
    skel: Option<&mut crate::pose::Skeleton>,
    defer_accessory: bool,
    shake_enabled: bool,
) {
    let parsed = crate::unity::parse_bundle_ref(bytes);
    parsed.configure_game_references_from_zip(game_root,source_zip);
    let source_set = |sk: &crate::pose::Skeleton| {
        let set = parsed.dynamic_bones_for_skeleton(sk).with_game_fixes(game_root);
        if shake_enabled { set } else { set.after_no_shake() }
    };
    // `OK_DBONE_DIAG=1`: how many DynamicBone components each part got, and from which script context -- so "the
    // bundle has none" and "we did not read them" can be told apart (2026-12-21: card 023's `[atoz]Pekora` back hair,
    // four DynamicBones in the game, none simulated here). Both the CLI and the game log carry it.
    let diag = std::env::var_os("OK_DBONE_DIAG").is_some();
    for m in meshes.iter_mut() {
        if let Some(sk) = m.smr_skel.as_mut() {
            // A garment state's renderer no opened state showed: it keeps its plain rig.
            if crate::unity::all_clothes_states() && !parsed.bone_implants_known(sk) { continue; }
            m.bone_implants = parsed.bone_implants_for_skeleton(sk);
            let set = source_set(sk);
            if diag {
                let line = format!("ok-extract: DBONEPART mesh={} components={} source_zip={} defer={defer_accessory} shake={shake_enabled}",
                    m.name, set.len(), source_zip.map(|p| p.display().to_string()).unwrap_or_else(|| "-".into()));
                eprintln!("{line}");
                crate::ffi::ffi_log(1, &line);
            }
            if !set.is_empty() {
                m.deferred_dbones = Some(set.clone());
                if !defer_accessory { crate::dbone::hang_set(&set, sk); }
            }
        }
    }
    if let Some(sk) = skel.filter(|_| !defer_accessory) {
        let set = source_set(sk);
        if !set.is_empty() { crate::dbone::hang_set(&set, sk); }
    }
}

pub(crate) fn is_dummy_part(mesh_name: &str, display: Option<&str>) -> bool {
    // ChaControl.ChangeHairNoAsync / ChangeAccessoryNoAsync skip only
    // ListInfo MainData == "p_dummy".
    let n = mesh_name.to_ascii_lowercase();
    let d = display.unwrap_or("").to_ascii_lowercase();
    n.contains("p_dummy") || d.contains("p_dummy")
}

#[cfg(test)]
mod dummy_part_tests {
    use super::*;
    /// A mod may register a hair slot whose own ChaList row is `p_dummy`, and skipping it is right: that is what
    /// `ChangeHairNoAsync` does. Measured row, from `enimaroah_Twilek_Head_v1.0.zipmod`'s
    /// `abdata/list/characustom/Twi'lek_Head-33_bo_hair_b_33.csv` (2026-11-28):
    ///
    /// ```text
    /// ID ,Kind,Possess,Name,MainManifest,MainAB             ,MainData,SetHair,ThumbAB             ,ThumbTex
    /// 990,0   ,1      ,None,abdata      ,chara/etc.unity3d  ,p_dummy ,0      ,chara/etc.unity3d   ,thumb_none
    /// ```
    ///
    /// The Twi'lek head replaces the head, so its hair slot is a placeholder and the character's visible hair is
    /// accessories. A card wearing it logs `skip dummy hair id=990 cat=101 Twilek Head` and looks right, on the card
    /// itself and on a bred child of it alike -- so that line is not a part gone missing, and the sideloader resolve
    /// is found (`enimaroah.TwilekHead` / "Twilek Head" / slot 990 / cat 101). It was mistaken for a breeding bug
    /// once (Docs/OK_BREEDING.md): do not "fix" it by matching the resolve's display name instead.
    #[test]
    fn a_mods_own_p_dummy_hair_row_is_skipped_but_its_display_name_is_not_what_decides() {
        // The row above: MainData decides, and it is the one the open passes as `mesh_name`.
        assert!(is_dummy_part("p_dummy", Some("None")));
        // The sideloader resolve's display name alone never makes a part a dummy: a real mod hair resolves to its own
        // row (`九泉-洛天依-公式服-后发` / `houfa`) and must be drawn.
        assert!(!is_dummy_part("houfa", Some("Twilek Head")));
        assert!(!is_dummy_part("", Some("Twilek Head")));
        // Vanilla's empty slot is the same shape with a Japanese name.
        assert!(is_dummy_part("p_dummy", Some("なし")));
    }
}

pub(crate) const EXTRACT_CACHE_VER: &str = "v-sacbody-353-native-mirrored-lossy-scale";
/// `o_body_a` SMR bone order for the mod-body skin data (`m_Skin` indices).
pub(crate) const SAC_BODY_BONES: &str = include_str!("../data/sac_body_bones.txt");

pub(crate) fn stamp_text(game_root: &Path, card: &Path, outfit: i32) -> String {
    let meta = crate::gamefs::metadata(card).ok();
    let len = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let mt = meta
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_micros())
        .unwrap_or(0);
    let me_cfg = game_root.join("BepInEx/config/com.deathweasel.bepinex.materialeditor.cfg");
    let sideloader_stamp=crate::gamefs::metadata(game_root.join("BepInEx/config/com.bepis.bepinex.sideloader.cfg")).ok().and_then(|m|Some((m.len(),m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_micros())));
    let me_stamp = crate::gamefs::metadata(me_cfg).ok().and_then(|m| {
        let modified = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_micros();
        Some((m.len(), modified))
    });
    let me_plugins: Vec<_> = [
        "BepInEx/plugins/KKS_Plugins/KKS_MaterialEditor.dll",
        "BepInEx/plugins/KKS_MaterialEditor.dll",
        "BepInEx/plugins/KK_Plugins/KK_MaterialEditor.dll",
        "BepInEx/plugins/KK_MaterialEditor.dll",
    ]
        .iter().map(|path| crate::gamefs::metadata(game_root.join(path)).ok().and_then(|m| {
            let modified = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_micros();
            Some((m.len(), modified))
        })).collect();
    format!(
        "{EXTRACT_CACHE_VER}|{len}|{mt}|{outfit}|{}|{}|mods={}|dynamicfix={}|implant={}|materialeditor={me_stamp:?}|materialeditorplugin={me_plugins:?}|sideloader={sideloader_stamp:?}|references={}",
        card.display(), crate::sqlcache::env_sig(),
        crate::sqlcache::mods_inventory_sig(&game_root.join("mods")), crate::dbone::dynamic_bones_fix_enabled(game_root),
        crate::dbone::implant::installed(game_root),crate::unity::references::begin_load(game_root)
    )
}

pub(crate) fn stamp_fresh(game_root: &Path, out_dir: &Path, card: Option<&Path>, outfit: i32) -> bool {
    let Some(card) = card else {
        return false;
    };
    let Ok(s) = crate::gamefs::read_to_string(out_dir.join(".ok_stamp")) else {
        return false;
    };
    s.trim() == stamp_text(game_root, card, outfit)
        && out_dir.join("body.obj").ok_is_file()
        && out_dir.join("manifest.json").ok_is_file()
}

pub(crate) fn png_from_ab(
    game_root: &Path,
    ab: &str,
    names: &[&str],
    cached: &[(String, Vec<u8>)],
) -> Option<Vec<u8>> {
    if let Some((_, b)) = pick_named_png(cached, names) {
        return Some(b);
    }
    if ab.is_empty() || ab == "0" {
        return None;
    }
    let path = game_root.join("abdata").join(ab);
    named_png_from_bundle(&path, names).map(|(_, b)| b)
}

/// Load a texture referenced by a list entry. Mod entries record their source
/// zipmod in `__zip`, so their assetbundles are read straight from the zipmod.
pub(crate) fn png_from_list_entry(
    game_root: &Path,
    entry: &ListEntry,
    names: &[&str],
    head_texs: &[(String, Vec<u8>)],
    body_texs: &[(String, Vec<u8>)],
) -> Option<Vec<u8>> {
    png_from_bundle(
        game_root,
        &entry.main_ab,
        entry.extra.get("__zip").map(|s| s.as_str()),
        names,
        head_texs,
        body_texs,
    )
}

/// `Character.CreateChara(..., hiPoly)`: preview and Studio use the high-poly
/// texture path. The game dump's bra/inner create RTs are 1024-wide, matching
/// the base texture rather than the 512-wide `_low` variant. ActionGame's
/// low-poly path remains available with `OK_FACE_HIPOLY=0`.
pub(crate) fn character_hi_poly() -> bool {
    std::env::var("OK_FACE_HIPOLY")
        .map(|v| v != "0")
        .unwrap_or(true)
}

pub(crate) fn meshes_for_accessory_entry(
    game_root: &Path,
    zip: Option<&Path>,
    entry: &ListEntry,
    card: &CardInfo,
    outfit: i32,
    property: &str,
) -> (Vec<ExtractedMesh>, Option<crate::pose::Skeleton>) {
    let (mut meshes, skel) = meshes_for_accessory_entry_prefab(game_root, zip, entry, card, outfit, property);
    apply_dynamic_bone_editor(&mut meshes, card, outfit, property);
    (meshes, skel)
}

/// DynamicBoneEditor sets the slot's component parameters on the instantiated accessory (after the prefab, per card
/// and outfit): applied to the slot's meshes, never inside the per-entry memo the prefab meshes come from. Every
/// accessory source path calls it (accessory_extract::emit too); setting the same values again is harmless.
pub(crate) fn apply_dynamic_bone_editor(meshes: &mut [ExtractedMesh], card: &CardInfo, outfit: i32, property: &str) {
    if let Some(slot) = accessory_slot_from_property(property) {
        let edits: Vec<&crate::dbone::DynamicBoneEdit> = card.dynamic_bone_edits.iter().filter(|e| e.coordinate == outfit && e.slot == slot as i32).collect();
        if !edits.is_empty() {
            for m in meshes.iter_mut() {
                if let (Some(set), Some(sk)) = (m.deferred_dbones.as_mut(), m.smr_skel.as_ref()) {
                    let changed = set.apply_editor(&edits, sk);
                    if changed > 0 && std::env::var_os("OK_DBONE_DIAG").is_some() { eprintln!("ok-extract: DynamicBoneEditor slot {slot} outfit {outfit} {}: {changed} component(s)", m.name); }
                }
            }
        }
    }
}

/// What `apply_clothes_options` asks of a garment's bundle.
pub(crate) struct GarmentFacts { groups: crate::unity::ClothesOptionGroups, meshes: Option<crate::unity::GarmentMeshes> }
fn garment_facts(bytes: &crate::unity::SourceBytes, entry: &ListEntry) -> GarmentFacts {
    let groups = crate::unity::clothes_option_groups(bytes, &entry.main_data);
    let named = groups.opt.iter().chain(&groups.sleeves).any(|g| !g.is_empty());
    let meshes = if named { crate::unity::parse_bundle_ref(bytes).garment_meshes(&entry.main_data) } else { None };
    GarmentFacts { groups, meshes }
}
fn garment_facts_key(zip: Option<&Path>, entry: &ListEntry) -> String { format!("{zip:?}|{}|{}", entry.main_ab, entry.main_data) }
fn garment_facts_of_open(zip: Option<&Path>, entry: &ListEntry) -> Option<std::sync::Arc<GarmentFacts>> {
    open_mesh_share()?.garments.lock().unwrap_or_else(|e| e.into_inner()).get(&garment_facts_key(zip, entry)).cloned()
}
/// A prefetch helper's extra work for a garment it just decoded, while its bundle is still parsed on that thread: the
/// answers `apply_clothes_options` wants (kept in the open's table) ...
fn prefetch_garment_facts(game_root: &Path, zip: Option<&Path>, entry: &ListEntry) {
    let (Some(share), Some(shared)) = (open_mesh_share(), accessory_bundle_shared(game_root, zip, entry)) else { return };
    let facts = std::sync::Arc::new(garment_facts(&shared.0, entry));
    share.garments.lock().unwrap_or_else(|e| e.into_inner()).insert(garment_facts_key(zip, entry), facts);
}
/// ... and the pictures its create bake starts from. Only the decode is wanted: it is kept by content for the process
/// (`png_transform_cache`), so the bake finds it whichever source it takes the picture from.
fn prefetch_garment_textures(game_root: &Path, entry: &ListEntry) {
    for (main, mask) in crate::catalog_textures::CLOTHES_CREATE_KEYS {
        for key in [main, mask] { let _ = crate::catalog_textures::clothes_list_png(game_root, entry, key, &[], &[]); }
    }
}
fn is_garment(entry: &ListEntry) -> bool { (105..=112).contains(&entry.category_no) }

/// `ChaControl.DrawOption`／`DrawSode` on a worn garment: the renderers under `objOpt01/02` show when that option is not
/// hidden, those under `objSleeves0{n+1}` only for the card's sleeve type. Turning a group off drops the meshes whose
/// renderers all sit under it; turning on a group the prefab ships inactive (the other sleeves) adds its meshes from
/// the prefab including disabled objects. Only the garment's own component counts, as in the game (`cusClothesCmp`).
pub(crate) fn apply_clothes_options(
    game_root: &Path,
    zip: Option<&Path>,
    entry: &ListEntry,
    card: &CardInfo,
    kind: usize,
    meshes: &mut Vec<ExtractedMesh>,
    skel: Option<&mut crate::pose::Skeleton>,
) {
    let hide = card.clothes_hide_opt.get(kind).copied().unwrap_or([false; 2]);
    let Some(shared) = accessory_bundle_shared(game_root, zip, entry) else { return };
    // Worked out by the prefetch helper that decoded this garment, where there was one.
    let facts = garment_facts_of_open(zip, entry).unwrap_or_else(|| std::sync::Arc::new(garment_facts(&shared.0, entry)));
    let groups = &facts.groups;
    let mut wanted: Vec<(&[i64], bool)> = vec![(&groups.opt[0], !hide[0]), (&groups.opt[1], !hide[1])];
    if kind == 0 {
        for (i, g) in groups.sleeves.iter().enumerate() { wanted.push((g, i as i32 == card.sleeves_type)); }
    }
    let on: std::collections::HashSet<i64> = wanted.iter().filter(|(_, w)| *w).flat_map(|(g, _)| g.iter().copied()).collect();
    let off: std::collections::HashSet<i64> = wanted.iter().filter(|(_, w)| !*w).flat_map(|(g, _)| g.iter().copied()).filter(|id| !on.contains(id)).collect();
    if on.is_empty() && off.is_empty() { return; }
    let before = meshes.len();
    meshes.retain(|m| m.renderer_ids.is_empty() || !m.renderer_ids.iter().all(|id| off.contains(id)));
    let removed = before - meshes.len();
    let shown: std::collections::HashSet<i64> = meshes.iter().flat_map(|m| m.renderer_ids.iter().copied()).collect();
    let mut added = 0;
    let missing: std::collections::HashSet<i64> = on.iter().filter(|id| !shown.contains(id)).copied().collect();
    if !missing.is_empty() && facts.meshes.as_ref().is_none_or(|m| m.could_add(entry.category_no, &missing)) {
        let (bytes, source_zip) = (&shared.0, shared.1.clone());
        let parsed = crate::unity::parse_bundle_ref(bytes);
        let (mut extra, _) = parsed.meshes_for_maindata_including_disabled_with_category(&entry.main_data, entry.category_no);
        extra.retain(|m| m.renderer_ids.iter().any(|id| on.contains(id) && !shown.contains(id))
            && !m.renderer_ids.iter().any(|id| off.contains(id))
            && !is_dummy_part(&m.name, Some(&entry.name)));
        if !extra.is_empty() {
            hang_part_dynamic_bones(game_root, source_zip.as_deref(), bytes, &mut extra, skel, true, true);
            added = extra.len();
            meshes.extend(extra);
        }
    }
    if removed + added > 0 || std::env::var_os("OK_DIAG").is_some() {
        eprintln!("ok-extract: clothes options kind={kind} hide={hide:?} sleeves={} -{removed} +{added} meshes ({})", card.sleeves_type, entry.name);
    }
}

pub(crate) fn meshes_for_accessory_entry_prefab(
    game_root: &Path,
    zip: Option<&Path>,
    entry: &ListEntry,
    card: &CardInfo,
    outfit: i32,
    property: &str,
) -> (Vec<ExtractedMesh>, Option<crate::pose::Skeleton>) {
    let slot = accessory_slot_from_property(property);
    let shake_enabled = slot.and_then(|s| card.accessory.get(s))
        .is_none_or(|part| !part.no_shake);
    let normal = meshes_for_entry_shake(game_root, zip, entry, shake_enabled);
    let Some(slot) = slot else { return normal };
    let has_renderer_overrides = card.acc_state_sync.any_render_show_in_slot(outfit, slot as i32) || card.me_renderer_on.iter().any(|(ot, coord, s, _)| {
        *ot == 2 && *coord == outfit && *s == slot as i32
    });
    if !has_renderer_overrides {
        return normal;
    }
    // Material Editor applies renderer visibility after the prefab is loaded.
    // Only explicit Enabled=1 may restore a default-disabled candidate.
    // An Enabled=0 row for another renderer must not enable every sibling.
    let Some(shared) = accessory_bundle_shared(game_root, zip, entry) else { return normal };
    let (bytes,source_zip)=(&shared.0,shared.1.clone());
    let parsed = crate::unity::parse_bundle_ref(bytes);
    let (mut meshes, mut skel) = parsed.meshes_for_maindata_including_disabled(&entry.main_data);
    if meshes.is_empty() {
        return normal;
    }
    meshes.retain(|m| normal.0.iter().any(|n|n.path_id==m.path_id&&n.renderer_ids.iter().any(|id|m.renderer_ids.contains(id))) ||
        m.renderer_names.iter().any(|name|card.me_renderer_on.contains(&(2,outfit,slot as i32,name.to_ascii_lowercase()))
            || card.acc_state_sync.has_render_show_for(outfit, slot as i32, name)));
    hang_part_dynamic_bones(game_root, source_zip.as_deref(), &bytes, &mut meshes, skel.as_mut(), true, shake_enabled);
    meshes.retain(|m| !is_dummy_part(&m.name, Some(&entry.name)));
    (meshes, skel)
}

#[cfg(test)]
mod shortcut_tests {
    use super::*;
    use std::collections::HashSet;
    /// The three answers an open now takes from less than the whole bundle (2026-12-22) are the whole bundle's: a
    /// texture's name and wrap from the head of its object, "does this bundle hold the prefab" from its container, and
    /// "would the disabled objects add an option mesh" from the node table. Cards: OK_RULE_CARDS, a file of paths.
    ///   cargo test --release --lib -- --ignored --nocapture answers_from_part_of_a_bundle
    #[test]
    #[ignore = "reads the installation (OK_TEST_GAME_ROOT) and the cards listed in OK_RULE_CARDS"]
    fn answers_from_part_of_a_bundle_are_the_whole_bundles() {
        let game = crate::test_support::game();
        let list = std::fs::read_to_string(std::env::var("OK_RULE_CARDS").expect("OK_RULE_CARDS")).unwrap();
        crate::modsindex::prepare_installation(&game.join("mods"), false).expect("the installation's index");
        let mut zips: std::collections::BTreeSet<PathBuf> = Default::default();
        for card in list.lines().map(|l| l.trim_start_matches('\u{feff}').trim()).filter(|l| !l.is_empty()) {
            let Ok(card) = crate::card::parse_card_outfit(Path::new(card), 0) else { continue };
            let wanted: HashSet<String> = card.resolves.iter().filter(|r| (105..=112).contains(&r.category_no)).map(|r| r.mod_id.clone()).collect();
            if !wanted.is_empty() { zips.extend(crate::mods::find_guids(&game.join("mods"), Some(&wanted)).into_values()); }
        }
        let (mut bundles, mut textures, mut names, mut garments, mut adds) = (0, 0, 0, 0, 0);
        // In the order of their ids: a map's own order drew other garments each run, and one run in a few had too few
        // with option meshes to check anything (2026-12-22).
        let sources: Vec<(PathBuf, ListEntry)> = zips.iter().take(60).flat_map(|zip| {
            let catalog = crate::list::zipmod_catalog(zip);
            let mut of: Vec<&ListEntry> = catalog.by_id.values().filter(|e| is_garment(e) && !e.main_data.is_empty()).collect();
            of.sort_by_key(|e| (e.category_no, e.id));
            of.into_iter().take(3).map(|e| (zip.clone(), e.clone())).collect::<Vec<_>>()
        }).collect();
        for (zip, entry) in &sources {
            {
                let Some((_, bytes)) = crate::mods::zipmod_one_unity3d_source(zip, &entry.main_ab) else { continue };
                bundles += 1;
                let parsed = crate::unity::parse_bundle_uncached(bytes.clone());
                textures += parsed.compare_texture_heads(40);
                // Ask before the directory exists: that is the shortcut; then the directory itself.
                let mut ask: Vec<String> = vec![entry.main_data.clone(), entry.main_data.to_ascii_uppercase(), "no_such_prefab".into(), String::new()];
                ask.extend(crate::unity::parse_bundle_uncached(bytes.clone()).prefab_directory().objects.iter().flatten().take(60).cloned());
                let quick: Vec<bool> = ask.iter().map(|n| parsed.contains_prefab(n)).collect();
                let whole = parsed.prefab_directory();
                for (n, q) in ask.iter().zip(quick) { assert_eq!(q, whole.contains(n), "{} {n}", zip.display()); names += 1; }
                assert_eq!(crate::unity::prefab_node_names(&bytes, &entry.main_data), crate::unity::prefab_node_names_whole(&bytes, &entry.main_data),
                    "{} {}", zip.display(), entry.main_data);
                let facts = garment_facts(&bytes, entry);
                let Some(meshes) = &facts.meshes else { continue };
                assert!(!meshes.could_add(entry.category_no, &HashSet::from([1])), "a renderer the prefab has not");
                let (all, _) = parsed.meshes_for_maindata_including_disabled_with_category(&entry.main_data, entry.category_no);
                for id in facts.groups.opt.iter().chain(&facts.groups.sleeves).flatten() {
                    let decoded = all.iter().any(|m| m.renderer_ids.contains(id));
                    let could = meshes.could_add(entry.category_no, &HashSet::from([*id]));
                    // (`could` may say yes to a mesh that then fails to decode; it must never say no to one that does not)
                    assert!(could || !decoded, "{} {} renderer {id}", zip.display(), entry.main_data);
                    if could != decoded { println!("SHORTCUT could but did not: {} {} {id}", zip.display(), entry.main_data); }
                    adds += usize::from(decoded);
                }
                garments += 1;
            }
        }
        println!("SHORTCUT bundles={bundles} textures={textures} names={names} garments={garments} option renderers decoded={adds}");
        assert!(bundles > 10 && textures > 50 && names > 200 && garments > 2 && adds > 2);
    }
}

#[cfg(test)]
mod background_prefetch_tests {
    use super::*;
    use std::sync::atomic::Ordering::SeqCst;

    /// **A background open's prefetch helper gives way to a foreground open.** The helper runs on the shared pool;
    /// before 2026-12-22 it never knew its open was background, so a clothing warm-up the user's click preempted kept
    /// decoding everything it had queued, and the clicked card ran without help (秋无际 10.0 s against 1.3 s). With a
    /// foreground open waiting, the item comes back "not prefetched" (`Some(None)`) instead of decoded.
    /// Reverse: drop the `check_preempted` in the helper loop -- the item is decoded (`Some(Some(..))`).
    #[test]
    fn a_background_opens_helper_gives_way_to_a_foreground_open() {
        std::thread::spawn(|| {
            let root = std::env::temp_dir().join("ok_bg_prefetch_test_no_game");
            let entry = ListEntry { category_no: 105, id: 1, name: "x".into(), main_ab: "chara/ok_bg_prefetch_test.unity3d".into(),
                main_data: "p_ok_bg_prefetch_test".into(), ..Default::default() };
            set_thread_background(true);
            FOREGROUND_OPENS.fetch_add(1, SeqCst);
            prefetch_entries_with(&root, vec![(None, entry, true)], true);
            // A garment has a second slot, for its pictures: it has to be answered as well, or the open waits forever.
            let (pictures, slots): (Vec<_>, Vec<_>) = ENTRY_PREFETCH.with(|c| c.borrow().as_ref().map(|s| s.iter().map(|(id, (s, _))| (id.clone(), s.clone())).collect::<Vec<_>>())
                .unwrap_or_default()).into_iter().partition(|(id, _)| id.starts_with("pictures|"));
            let slots: Vec<PrefetchSlot> = slots.into_iter().map(|(_, s)| s).collect();
            assert_eq!((slots.len(), pictures.len()), (1, 1), "the item was handed to a helper");
            for (_, slot) in &pictures {
                let mut done = slot.0.lock().unwrap();
                while done.is_none() { done = slot.1.wait(done).unwrap(); }
            }
            let answer = {
                let mut done = slots[0].0.lock().unwrap();
                while done.is_none() { done = slots[0].1.wait(done).unwrap(); }
                done.as_ref().map(|r| r.is_some())
            };
            FOREGROUND_OPENS.fetch_sub(1, SeqCst);
            clear_entry_prefetch();
            set_thread_background(false);
            assert_eq!(answer, Some(false), "a background helper must not decode while a foreground open waits");
        }).join().unwrap();
    }

    /// Reverse: insert it first instead of second -- the head, asked for at once, waits behind a second of reading.
    #[test]
    fn the_largest_archive_goes_second_and_the_rest_keep_their_order() {
        const M: u64 = 1 << 20;
        let order = |sizes: &[u64]| largest_archive_early((0..sizes.len()).collect(), |i| sizes[*i]);
        assert_eq!(order(&[5 * M, 6 * M, 129 * M, 7 * M, 129 * M]), [0, 2, 1, 3, 4]);
        assert_eq!(order(&[5 * M, 6 * M, 63 * M]), [0, 1, 2], "small archives stay where they are");
        assert_eq!(order(&[300 * M, 6 * M, 129 * M]), [0, 1, 2], "already first");
        assert!(order(&[]).is_empty());
    }

    /// **A background open gets no prefetch helpers at all** (2026-12-22): an item a helper is decoding cannot be
    /// stopped, and a preempted open waits for it (拾光 2.4 s). Reverse: drop the early return for a background
    /// thread -- the item is handed to a helper and a slot appears.
    #[test]
    fn a_background_open_starts_no_helpers() {
        std::thread::spawn(|| {
            let root = std::env::temp_dir().join("ok_bg_prefetch_test_no_game");
            let entry = ListEntry { category_no: 105, id: 2, name: "x".into(), main_ab: "chara/ok_bg_prefetch_test.unity3d".into(),
                main_data: "p_ok_bg_prefetch_test_2".into(), ..Default::default() };
            set_thread_background(true);
            prefetch_entries_with(&root, vec![(None, entry, true)], false);
            let slots = ENTRY_PREFETCH.with(|c| c.borrow().as_ref().map_or(0, |s| s.len()));
            clear_entry_prefetch();
            set_thread_background(false);
            assert_eq!(slots, 0, "a background open must not hand items to helpers");
        }).join().unwrap();
    }

    /// **Prefetch helpers leave half the pool to the open's own thread** (2026-12-22): on the default eight-thread
    /// pool, eight helpers held every pool thread and 秋无际's hair gloss (14 ms alone) waited 640–800 ms for one.
    /// Reverse: make the cap the whole pool -- the first assertion goes red.
    #[test]
    fn prefetch_helpers_take_at_most_half_the_pool() {
        assert_eq!(prefetch_helper_cap(8, None), 4, "the default pool of eight keeps four threads for the open");
        assert_eq!(prefetch_helper_cap(1, None), 1, "a pool of one still gets a helper");
        assert_eq!(prefetch_helper_cap(64, None), PREFETCH_HELPERS, "never more than PREFETCH_HELPERS");
        assert_eq!(prefetch_helper_cap(8, Some(6)), 6, "OK_PREFETCH_HELPERS overrides");
        assert_eq!(prefetch_helper_cap(8, Some(0)), 4, "zero is not a count");
    }

    /// **Working out clothing reference flags gives way between garments** (2026-12-22): each garment reads its whole
    /// bundle, and the reader's clothing-rules warm-up did all four while holding the original-card lock, so the card
    /// the user clicked next waited for it. A background thread gets `Err` once a foreground open waits; a foreground
    /// one is never stopped. Reverse: drop the `check_preempted()?` in the loop -- the background call answers `Ok`.
    #[test]
    fn clothing_reference_flags_give_way_to_a_foreground_open() {
        std::thread::spawn(|| {
            let root = std::env::temp_dir().join("ok_reference_flags_test_no_game");
            let top = ListEntry { category_no: 105, id: 3, name: "x".into(), main_ab: "chara/ok_reference_flags_test.unity3d".into(),
                main_data: "p_ok_reference_flags_test".into(), ..Default::default() };
            let selected: Vec<SelectedClothes> = vec![Some((top, String::new(), None)), None, None, None];
            assert_eq!(selected_clothes_reference_flags(&root, &selected), Ok([false; 4]), "nothing waits: it answers");
            set_thread_background(true);
            FOREGROUND_OPENS.fetch_add(1, SeqCst);
            let yielded = selected_clothes_reference_flags(&root, &selected);
            FOREGROUND_OPENS.fetch_sub(1, SeqCst);
            set_thread_background(false);
            assert!(yielded.is_err(), "a background caller must give way while a foreground open waits");
        }).join().unwrap();
    }

    /// **Starting the prefetch works out no item's key on the open's own thread** (2026-12-22): naming a key reads the
    /// item's bundle, and done there item by item it held up every heavy card 150–840 ms before any helper started.
    /// The helper works it out and records it with the result; the open's thread, asking for the item, gets the
    /// helper's key from the open's shared table instead of working it out again.
    /// Reverse: work the keys out first (the `OK_PREFETCH_KEYS_FIRST` loop, without its switch) -- the count is 2.
    #[test]
    fn starting_the_prefetch_works_out_no_key_on_the_opens_thread() {
        std::thread::spawn(|| {
            let root = std::env::temp_dir().join("ok_prefetch_keys_test_no_game");
            let item = |n: i32| ListEntry { category_no: 105, id: n, name: "x".into(), main_ab: format!("chara/ok_prefetch_keys_{n}.unity3d"),
                main_data: format!("p_ok_prefetch_keys_{n}"), ..Default::default() };
            let before = SQL_KEYS_WORKED_OUT.with(|c| c.get());
            prefetch_entries_with(&root, vec![(None, item(1), true), (None, item(2), true)], false);
            let at_start = SQL_KEYS_WORKED_OUT.with(|c| c.get()) - before;
            // The helpers' keys reach the asker: each slot's keys are the asker's own.
            let held: Vec<(PrefetchSlot, PrefetchKeys)> = ENTRY_PREFETCH.with(|c| c.borrow().as_ref()
                .map(|s| s.iter().filter(|(id, _)| !id.starts_with("pictures|")).map(|(_, v)| v.clone()).collect()).unwrap_or_default());
            assert_eq!(held.len(), 2, "both items were handed to helpers");
            for (slot, _) in &held {
                let mut done = slot.0.lock().unwrap();
                while done.is_none() { done = slot.1.wait(done).unwrap(); }
            }
            // Each helper recorded the keys it made its result under, and they name its own item. (Not compared with
            // a key worked out here afterwards: other tests running beside this one change process-wide parts of a
            // key -- the mounted pack -- and the asker's comparison then rightly refuses; that is its job.)
            let recorded: Vec<(String, String)> = held.iter().filter_map(|(_, k)| k.get().cloned()).collect();
            clear_entry_prefetch();
            assert_eq!(at_start, 0, "no key may be worked out on the open's thread before the helpers start");
            assert_eq!(recorded.len(), 2, "each helper records the keys it made its result under");
            for n in [1, 2] {
                assert!(recorded.iter().any(|(m, u)| m.contains(&format!("p_ok_prefetch_keys_{n}")) && u.contains(&format!("p_ok_prefetch_keys_{n}"))),
                    "item {n}'s keys name item {n}");
            }
        }).join().unwrap();
    }
}

#[cfg(test)]
mod open_mesh_share_tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    fn named(name: &str) -> ExtractedMesh { ExtractedMesh { name: name.into(), ..Default::default() } }

    /// A waiter gets the mesh the claimant published, and the table lets go of it once the last waiter took it.
    #[test]
    fn a_waiter_gets_the_published_mesh() {
        let share = OpenMeshShare::new();
        let (mut mine, theirs) = share.claim(7, &[1, 2]);
        assert_eq!((mine.ids(), theirs.len()), (vec![1, 2], 0));
        let (later, waited) = share.claim(7, &[1]);
        assert!(later.ids().is_empty(), "an id already claimed must not be claimed again");
        mine.publish(|id| Some(named(&format!("m{id}"))));
        assert_eq!(wait_mesh(&waited[0].1).map(|m| m.name.clone()), Some("m1".into()));
        // Taken by its only waiter: not kept any longer.
        assert!(matches!(waited[0].1.0.lock().unwrap().phase, MeshPhase::NotKept));
        // Another bundle's mesh with the same path id is a different mesh.
        let (other, _) = share.claim(8, &[1]);
        assert_eq!(other.ids(), vec![1]);
    }

    /// The claimant fails (panics before publishing): the waiter must not wait forever -- it gets None and decodes
    /// for itself (协调者 2026-12-21: 先来的那边解码失败或 panic，后来的那边要自己解).
    #[test]
    fn a_claimant_that_panics_does_not_hang_its_waiter() {
        let share = std::sync::Arc::new(OpenMeshShare::new());
        let (claimed_tx, claimed_rx) = mpsc::channel();
        let (go_tx, go_rx) = mpsc::channel::<()>();
        let a = { let share = share.clone(); std::thread::spawn(move || {
            let (_claim, _) = share.claim(3, &[10]);
            claimed_tx.send(()).unwrap();
            go_rx.recv().unwrap();
            panic!("decode failed (test)");
        }) };
        claimed_rx.recv().unwrap();
        let (none_mine, theirs) = share.claim(3, &[10]);
        assert!(none_mine.ids().is_empty() && theirs.len() == 1);
        let (done_tx, done_rx) = mpsc::channel();
        let slot = theirs[0].1.clone();
        std::thread::spawn(move || { done_tx.send(wait_mesh(&slot).is_none()).unwrap(); });
        go_tx.send(()).unwrap();
        assert!(a.join().is_err(), "the claimant was meant to panic");
        let decode_yourself = done_rx.recv_timeout(Duration::from_secs(10)).expect("the waiter hung after the claimant panicked");
        assert!(decode_yourself, "a panicked claimant's mesh must come back as None (decode it yourself)");
    }

    /// A claimant that publishes a decode failure (no mesh) also sends its waiter to decode for itself.
    #[test]
    fn a_failed_decode_sends_the_waiter_to_decode_itself() {
        let share = OpenMeshShare::new();
        let (mut mine, _) = share.claim(4, &[5]);
        let (_, theirs) = share.claim(4, &[5]);
        mine.publish(|_| None);
        assert!(wait_mesh(&theirs[0].1).is_none());
    }

    /// The table belongs to one open: after the open ends (`clear_entry_prefetch`) this thread has none, and the next
    /// open's table knows nothing of the last one's meshes -- it claims the same mesh afresh rather than being handed
    /// (or waiting for) the previous card's (协调者 2026-12-21: 第二张拿不到第一张的结果).
    #[test]
    fn the_next_open_does_not_see_the_last_opens_meshes() {
        let first = begin_open_mesh_share();
        assert!(open_mesh_share().is_some_and(|s| std::sync::Arc::ptr_eq(&s, &first)));
        let (mut mine, _) = first.claim(9, &[1]);
        let (_, waiting) = first.claim(9, &[1]);
        mine.publish(|_| Some(named("first card's mesh")));
        clear_entry_prefetch();
        assert!(open_mesh_share().is_none(), "the open's table outlived the open");
        let second = begin_open_mesh_share();
        assert!(!std::sync::Arc::ptr_eq(&first, &second));
        let (fresh, theirs) = second.claim(9, &[1]);
        assert_eq!((fresh.ids(), theirs.len()), (vec![1], 0), "the next open was handed the last open's mesh");
        drop(fresh);
        clear_entry_prefetch();
        // The first table is only alive through this test's own handles (nothing process-wide holds it).
        drop(waiting);
        assert_eq!(std::sync::Arc::strong_count(&first), 1);
    }
}

#[cfg(test)]
mod clothes_option_tests {
    use super::*;
    /// Lists the game's garments whose prefab has option／sleeve groups, and what each group drops or adds:
    /// `OK_GAME=D:/XKoikatuSunshine cargo test --lib clothes_option_survey -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn clothes_option_survey() {
        // The installation this machine has: OK_GAME (else OK_GAME_ROOT). No default -- a path written here is one machine's.
        let Some(game) = std::env::var_os("OK_GAME").or_else(|| std::env::var_os("OK_GAME_ROOT")).map(PathBuf::from) else { return };
        let cat = crate::list::load_characustom_dir(&game.join("abdata/list/characustom"));
        let mut rows: Vec<_> = cat.by_id.values().filter(|e| (105..=112).contains(&e.category_no) && !e.main_data.is_empty()).collect();
        rows.sort_by_key(|e| (e.category_no, e.id));
        let (mut with_opt, mut with_sleeves) = (0, 0);
        for e in rows {
            let Some(shared) = accessory_bundle_shared(&game, None, e) else { continue };
            let g = crate::unity::clothes_option_groups(&shared.0, &e.main_data);
            if !g.opt_present.iter().any(|b| *b) && !g.sleeves_present.iter().any(|b| *b) { continue; }
            with_opt += g.opt_present.iter().any(|b| *b) as usize;
            with_sleeves += g.sleeves_present.iter().any(|b| *b) as usize;
            println!("cat={} id={} {} {} opt={:?} sleeves={:?} use={:?} acc={} def={:?}", e.category_no, e.id, e.main_data, e.name,
                g.opt.iter().map(Vec::len).collect::<Vec<_>>(), g.sleeves.iter().map(Vec::len).collect::<Vec<_>>(), g.use_color, g.has_accessory_renderer, g.def_colors[0]);
        }
        println!("garments with options {with_opt}, with sleeves {with_sleeves}");
    }

    /// Which ClothesKind each of the maker's clothes pages edits: `CvsClothes.typeClothes` is the component's first
    /// serialized field (after the MonoBehaviour header: m_GameObject, m_Enabled, m_Script, m_Name). The game's level
    /// files carry no type trees, so MonoBehaviours are grouped by script and the groups whose first ints are clothes
    /// kinds are printed: `OK_GAME=D:/XKoikatuSunshine cargo test --lib clothes_page_kinds -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn clothes_page_kinds() {
        // The installation this machine has: OK_GAME (else OK_GAME_ROOT). No default -- a path written here is one machine's.
        let Some(game) = std::env::var_os("OK_GAME").or_else(|| std::env::var_os("OK_GAME_ROOT")).map(PathBuf::from) else { return };
        let data = game.join("KoikatsuSunshine_Data");
        for e in std::fs::read_dir(&data).unwrap().flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !name.starts_with("level") || name.contains('.') { continue; }
            let Ok(ser) = unity_asset_binary::asset::parse_serialized_file(std::fs::read(e.path()).unwrap()) else { continue };
            let mut groups: std::collections::BTreeMap<(i32, i64), Vec<(i32, u32)>> = Default::default();
            for h in ser.object_handles().filter(|h| h.class_id() == 114) {
                let Ok(raw) = h.raw_data() else { continue };
                if raw.len() < 36 { continue; }
                let i32_at = |o: usize| i32::from_le_bytes(raw[o..o + 4].try_into().unwrap());
                let script = (i32_at(16), i64::from_le_bytes(raw[20..28].try_into().unwrap()));
                let n = i32_at(28).max(0) as usize;
                let at = 32 + ((n + 3) & !3);
                if raw.len() < at + 4 { continue; }
                groups.entry(script).or_default().push((i32_at(at), h.byte_size()));
            }
            for (script, rows) in groups {
                let kinds: Vec<i32> = rows.iter().map(|r| r.0).collect();
                if (7..=10).contains(&rows.len()) && kinds.iter().all(|k| (0..9).contains(k)) && rows.iter().all(|r| r.1 > 400) {
                    let mut k = kinds.clone(); k.sort();
                    println!("{name} script={script:?} n={} kinds={k:?} sizes={:?}", rows.len(), rows.iter().map(|r| r.1).collect::<Vec<_>>());
                }
            }
        }
    }
}
