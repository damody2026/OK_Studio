//! The appearance catalogue kept per installation, per zipmod (walkthrough 2026-12-18 B1).
//!
//! Before: one JSON per signature of the whole `abdata` + `mods` listing, so one mod added, removed or merely touched
//! rebuilt all of it -- every zipmod's list files read again, 7,352 archives, 3 min 11 s cold and ~50 s warm, at
//! every reader start that saw any change. Now: one file per installation (`catalog-v2.json` in the caller's cache
//! folder -- the reader's own `Saved/AppearanceEditor/cache`, never in a package), holding each zipmod's rows keyed
//! by its path, size and write time. A start lists the tree (names and `stat` only, nothing opened), reuses every
//! archive whose size and time are what the file says, reads only the new and changed ones and drops the removed
//! ones. The result is item for item what a full read gives (`incremental_equals_full` below).
//!
//! **Not a cache of a card open** (the user's rule, Docs/CARD_OPEN_PERF_20261117.md 第十節): it answers "what can
//! be picked in this installation", the same for every card, the kind of shared cache the rule allows.
//!
//! The reading runs in a pool of its own whose threads belong to no open and run below normal priority (the same
//! pool shape as `prewarm`): a card opened meanwhile neither waits on it nor has these reads counted as its own --
//! and, the reason that matters for correctness, an original card's narrow mods view (gamefs `narrow_allows_archive`)
//! refuses archives it does not name to every thread that is not marked outside the opens, which would have stored
//! those archives here as empty. While a card is opening it waits between archives as well.
//!
//! A file that cannot be read or parsed (damaged, a different version, another root) counts as empty and is
//! rebuilt, never as an empty catalogue.
use super::Item;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const VERSION: u32 = 2;
const FILE: &str = "catalog-v2.json";

#[derive(Serialize, Deserialize, Clone)]
struct ZipRows {
    size: u64,
    mtime: u128,
    guid: String,
    rows: Vec<crate::list::ListEntry>,
}

#[derive(Serialize, Deserialize, Default)]
struct Store {
    version: u32,
    root: String,
    /// the categories the panel picks from (`targets()`): a change of them reads everything again
    categories: Vec<i32>,
    original_sig: String,
    original: Vec<crate::list::ListEntry>,
    zips: BTreeMap<String, ZipRows>,
}

/// How long each part took, for the one log line (the walkthrough could not tell where 50 s went).
#[derive(Default, Debug)]
pub(super) struct Timing {
    pub list_ms: u128,
    pub load_ms: u128,
    pub read_ms: u128,
    pub write_ms: u128,
    pub reused: usize,
    pub read: usize,
    pub dropped: usize,
    pub waited_ms: u128,
    pub store: String,
}

fn hash(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}

fn stamp(p: &Path) -> Option<(u64, u128)> {
    let m = std::fs::metadata(p).ok()?;
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    Some((m.len(), t))
}

fn list_signature(dir: &Path) -> String {
    fn walk(p: &Path, out: &mut Vec<String>) {
        if let Ok(rd) = crate::gamefs::read_dir(p) {
            for e in rd.flatten() {
                let p = e.path();
                if crate::gamefs::GamePath::ok_is_dir(p.as_path()) {
                    walk(&p, out)
                } else if let Some((len, t)) = stamp(&p) {
                    out.push(format!("{}:{len}:{t}", p.display()));
                }
            }
        }
    }
    let mut v = Vec::new();
    walk(dir, &mut v);
    v.sort();
    hash(&v.join("\n"))
}

/// The pool the catalogue reads in: outside every open, below normal priority (lib.rs `prewarm`'s shape).
fn pool() -> Option<&'static rayon::ThreadPool> {
    static POOL: std::sync::OnceLock<Option<rayon::ThreadPool>> = std::sync::OnceLock::new();
    POOL.get_or_init(|| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(crate::cpu_threads().max(2))
            .thread_name(|i| format!("OKAppearanceCatalog{i}"))
            .start_handler(|_| {
                crate::oklib::mark_outside_opens();
                crate::below_normal_priority();
            })
            .build()
            .ok()
    })
    .as_ref()
}

/// Gives way to a card being opened: the archive is read after the open is through (at most a minute, then anyway).
fn yield_to_opens(waited: &std::sync::atomic::AtomicU64) {
    let t = Instant::now();
    while crate::oklib::card_open_in_progress() && t.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(50));
    }
    waited.fetch_add(t.elapsed().as_millis() as u64, std::sync::atomic::Ordering::Relaxed);
}

fn read_zip(zip: &Path, allowed: &std::collections::HashSet<i32>) -> (String, Vec<crate::list::ListEntry>) {
    let guid = crate::mods::guids_from_zipmod(zip).into_iter().next().unwrap_or_default();
    let mut rows: Vec<crate::list::ListEntry> =
        crate::list::catalog_from_zipmod(zip).by_id.into_values().filter(|e| allowed.contains(&e.category_no)).collect();
    rows.sort_by_key(|e| (e.category_no, e.id));
    (guid, rows)
}

fn load(path: &Path, root: &str, categories: &[i32]) -> Store {
    let Ok(bytes) = std::fs::read(path) else { return Store::default() };
    match serde_json::from_slice::<Store>(&bytes) {
        Ok(s) if s.version == VERSION && s.root == root && s.categories == categories => s,
        Ok(_) => Store::default(),
        Err(e) => {
            let line = format!("ok-extract: appearance catalog store {} unreadable ({e}); rebuilding it", path.display());
            crate::ffi::ffi_log(1, &line);
            eprintln!("{line}");
            Store::default()
        }
    }
}

fn save(path: &Path, store: &Store) -> Result<(), String> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec(store).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The StripAll migrations' memo (mods.rs `strip_all_guids`, ~1.3 s the first time in a process): warmed in this pool
/// after the catalogue is handed back instead of before -- the picker does not use it, an apply does, and an apply
/// that comes first computes it itself (the memo is shared). Measured 2026-12-18: the reader's second start answered
/// the hair page in 1.0 s of catalogue plus 1.26 s of this; now the page has the 1.0 s.
pub(super) fn prepare_migrations_later(root: &Path) {
    let root = root.to_path_buf();
    let work = move || migrations_work(&root);
    match pool() {
        Some(p) => p.spawn(work),
        None => work(),
    }
}

/// The background job of `prepare_migrations_later`, on whatever thread runs it.
pub(super) fn migrations_work(root: &Path) {
    let t = Instant::now();
    crate::mods::prepare_strip_all_migrations(root);
    let line = format!("ok-extract: appearance catalog timing strip_all_migrations={}ms (in the background)", t.elapsed().as_millis());
    crate::ffi::ffi_log(0, &line);
    eprintln!("{line}");
}

/// The catalogue of `root`, reusing what `cache/catalog-v2.json` already holds.
pub(super) fn build(root: &Path, cache: &Path, allowed: &std::collections::HashSet<i32>) -> Result<(Vec<Item>, Timing), String> {
    let work = || build_here(root, cache, allowed);
    match pool() {
        Some(p) => p.install(work),
        None => work(),
    }
}

fn build_here(root: &Path, cache: &Path, allowed: &std::collections::HashSet<i32>) -> Result<(Vec<Item>, Timing), String> {
    use rayon::prelude::*;
    let mut timing = Timing::default();
    std::fs::create_dir_all(cache).map_err(|e| e.to_string())?;
    let store_path = cache.join(FILE);
    timing.store = store_path.display().to_string();
    let root_key = root.display().to_string();
    let mut categories: Vec<i32> = allowed.iter().copied().collect();
    categories.sort();

    let t = Instant::now();
    let mut zips = crate::mods::all_zipmods(&root.join("mods"));
    zips.sort();
    let stamped: Vec<(PathBuf, Option<(u64, u128)>)> = zips.into_par_iter().map(|z| { let s = stamp(&z); (z, s) }).collect();
    let list_dir = root.join("abdata/list/characustom");
    let original_sig = list_signature(&list_dir);
    timing.list_ms = t.elapsed().as_millis();

    let t = Instant::now();
    let old = load(&store_path, &root_key, &categories);
    timing.load_ms = t.elapsed().as_millis();

    let t = Instant::now();
    let waited = std::sync::atomic::AtomicU64::new(0);
    let mut changed = old.version != VERSION;
    let original = if old.original_sig == original_sig && old.version == VERSION {
        old.original.clone()
    } else {
        changed = true;
        let mut rows: Vec<crate::list::ListEntry> =
            crate::list::load_characustom_dir(&list_dir).by_id.into_values().filter(|e| allowed.contains(&e.category_no)).collect();
        rows.sort_by_key(|e| (e.category_no, e.id));
        rows
    };
    let results: Vec<(String, ZipRows, bool)> = stamped
        .par_iter()
        .filter_map(|(zip, st)| {
            let (size, mtime) = (*st)?;
            let key = zip.to_string_lossy().into_owned();
            if let Some(prev) = old.zips.get(&key) {
                if prev.size == size && prev.mtime == mtime {
                    return Some((key, prev.clone(), false));
                }
            }
            yield_to_opens(&waited);
            let (guid, rows) = read_zip(zip, allowed);
            Some((key, ZipRows { size, mtime, guid, rows }, true))
        })
        .collect();
    timing.read_ms = t.elapsed().as_millis();
    timing.waited_ms = waited.load(std::sync::atomic::Ordering::Relaxed) as u128;
    timing.read = results.iter().filter(|r| r.2).count();
    timing.reused = results.len() - timing.read;
    let kept: std::collections::HashSet<&str> = results.iter().map(|r| r.0.as_str()).collect();
    timing.dropped = old.zips.keys().filter(|k| !kept.contains(k.as_str())).count();
    if timing.read > 0 || timing.dropped > 0 {
        changed = true;
    }

    let mut items = Vec::new();
    for e in &original {
        items.push(Item { key: hash(&format!("original|{original_sig}|{}|{}", e.category_no, e.id)), guid: String::new(), source: String::new(), entry: e.clone() });
    }
    for (src, z, _) in &results {
        for e in &z.rows {
            items.push(Item {
                key: hash(&format!("{src}|{}|{}|{}|{}", z.size, z.mtime, e.category_no, e.id)),
                guid: z.guid.clone(),
                source: src.clone(),
                entry: e.clone(),
            });
        }
    }
    items.sort_by(|a, b| (a.entry.category_no, &a.source, a.entry.id).cmp(&(b.entry.category_no, &b.source, b.entry.id)));

    if changed {
        let t = Instant::now();
        let store = Store {
            version: VERSION,
            root: root_key,
            categories,
            original_sig,
            original,
            zips: results.into_iter().map(|(k, z, _)| (k, z)).collect(),
        };
        save(&store_path, &store)?;
        timing.write_ms = t.elapsed().as_millis();
    }
    Ok((items, timing))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(items: &[Item]) -> Vec<(i32, i32, String, String, String)> {
        items.iter().map(|i| (i.entry.category_no, i.entry.id, i.entry.name.clone(), i.guid.clone(), i.source.clone())).collect()
    }

    /// The installed tree on this machine (OK_TEST_GAME, default D:/KoikatuSunshinezz): a fake root holding the
    /// installation's list folder and a handful of its zipmods; adding one, removing one and replacing one must each
    /// give exactly what a fresh full read of the same root gives, and a damaged store file must be rebuilt.
    #[test]
    #[ignore]
    fn incremental_equals_full() {
        let game = PathBuf::from(std::env::var("OK_TEST_GAME").unwrap_or_else(|_| "D:/KoikatuSunshinezz".into()));
        let mut zips = crate::mods::all_zipmods(&game.join("mods"));
        zips.sort();
        let allowed: std::collections::HashSet<i32> = super::super::targets().iter().map(|t| t.category).collect();
        // small archives that carry rows the panel lists
        let picked: Vec<PathBuf> = zips
            .iter()
            .filter(|z| std::fs::metadata(z).map(|m| m.len() < 3_000_000).unwrap_or(false))
            .filter(|z| !read_zip(z, &allowed).1.is_empty())
            .take(4)
            .cloned()
            .collect();
        assert_eq!(picked.len(), 4, "need four small zipmods with picker rows under {}", game.display());
        let tmp = std::env::temp_dir().join(format!("ok-appearance-catalog-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let root = tmp.join("game");
        let list = root.join("abdata/list/characustom");
        std::fs::create_dir_all(&list).unwrap();
        for e in std::fs::read_dir(game.join("abdata/list/characustom")).unwrap().flatten() {
            if e.path().is_file() {
                std::fs::copy(e.path(), list.join(e.file_name())).unwrap();
            }
        }
        let mods = root.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        let put = |i: usize| std::fs::copy(&picked[i], mods.join(picked[i].file_name().unwrap())).unwrap();
        put(0);
        put(1);
        put(2);
        let cache = tmp.join("cache");
        let full = |tag: &str| build_here(&root, &tmp.join(format!("full-{tag}")), &allowed).unwrap().0;
        let check = |tag: &str, want_read: usize, want_dropped: usize| {
            let (inc, t) = build_here(&root, &cache, &allowed).unwrap();
            eprintln!("{tag}: {t:?}");
            assert_eq!(rows(&inc), rows(&full(tag)), "{tag}: incremental differs from a full read");
            assert_eq!((t.read, t.dropped), (want_read, want_dropped), "{tag}: read/dropped");
            inc.len()
        };
        let first = check("first", 3, 0);
        assert!(first > 0);
        check("unchanged", 0, 0);
        put(3);
        check("added", 1, 0);
        std::fs::remove_file(mods.join(picked[0].file_name().unwrap())).unwrap();
        check("removed", 0, 1);
        // replaced: another archive's bytes under the same name
        std::fs::copy(&picked[0], mods.join(picked[1].file_name().unwrap())).unwrap();
        check("changed", 1, 0);
        // damaged store: rebuilt in full, not answered empty
        std::fs::write(cache.join(FILE), b"{ this is not json").unwrap();
        let n = check("damaged", 3, 0);
        assert!(n > 0);
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
