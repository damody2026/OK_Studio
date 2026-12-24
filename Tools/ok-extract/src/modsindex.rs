//! The mods tree's maps, carried **by the base library** as a database and built once by
//! `--oklib shared-ignore` (or `--oklib mods-index`): which archive declares each GUID, which archive replaces
//! each `abdata/...unity3d`, and which archives declare an UncensorSelector body, penis or balls.
//!
//! An open answers both from here with point queries. It never reads the installation's ~7300 manifests or central
//! directories, and it keeps **no per-card cache** (the user, 2026-11-24: an open must never read every mod, and
//! nothing is cached *per card*; a shared resource's own index is not that kind of cache -- "共用資源的快取是可以接受
//! 的，本來就要做好 db"). Before this, an original card's open reached `mods::tree_guid_index` and
//! `mods::build_override_index`, which read the whole tree (~2.8 s cold) and kept the answers per installation in
//! `mods/.ok_tree_guid_index.bin` and `mods/.ok_override_index.tsv`.
//!
//! The database is library data, like `shared_mods.txt`: the same command that regenerates that list regenerates it,
//! from one walk of the tree at library-build time. A GUID or a bundle it does not name is a **gap** the open reports
//! (`OKMODS unanswered`), not a reason to walk the tree. It is `<lib>/mods_index.db`, SQLite: `archive` (every zipmod
//! of that installation, in walk order) plus `guid`, `override`, `migration` and `uncensor` (rows pointing at
//! archives). `uncensor` was added on 2026-11-25 **without bumping the schema**: a database built before it simply
//! has no such table, the open reads those archives itself as it always did, and every other query keeps working --
//! a bump would have made every tree's index unusable until it was rebuilt, for a table only one caller needs.
//! Nothing is loaded whole: a lookup is one indexed query, so the reader's start and an open pay for the GUIDs they
//! ask about and nothing else.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use rusqlite::{Connection, OpenFlags};

pub const DB_FILE: &str = "mods_index.db";
/// Bumped when the tables change: an older file is ignored (and reported), never half-read.
pub const SCHEMA: i64 = 2;

/// What state the library's index is in. One judgement for the two callers that need it: the compatibility gate
/// (`resources.rs`, which turns it into `problems[]`) and the open path itself -- `card_absent_mods` must answer
/// "undeterminable" rather than count every GUID of the card as missing when the index is not usable. Two separate
/// judgements would drift apart, and the drift is what the packaged build hit on 2026-11-24 (a schema 1 library under
/// a build needing schema 2 read as 0 GUIDs, so Illya "lacked 42 mods" and the card opened anyway).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IndexHealth {
    /// No `mods_index.db` beside the library.
    Missing,
    /// There is a file, but SQLite cannot open or read it (truncated, not a database).
    Unreadable { detail: String },
    /// Built by another build of this program.
    Schema { found: i64, want: i64 },
    /// Readable and current, but it names no GUID at all: a degenerate index, never "this machine really has no mods".
    Empty,
    Ok { guids: i64, overrides: i64, migrations: i64 },
}

impl IndexHealth {
    pub fn is_ok(&self) -> bool { matches!(self, IndexHealth::Ok { .. }) }
}

/// The state of one library's index, read straight from the file (not through the memoized `open`, which drops the
/// schema it found). Memoized per library path: it is a shared resource's own metadata, read once per process.
pub fn health_of(lib: &Path) -> IndexHealth {
    static SEEN: OnceLock<RwLock<Vec<(PathBuf, IndexHealth)>>> = OnceLock::new();
    let slot = SEEN.get_or_init(|| RwLock::new(Vec::new()));
    if let Some((_, hit)) = slot.read().unwrap_or_else(|e| e.into_inner()).iter().find(|(p, _)| p == lib) {
        return hit.clone();
    }
    let answer = read_health(lib);
    let mut slot = slot.write().unwrap_or_else(|e| e.into_inner());
    slot.retain(|(p, _)| p != lib);
    slot.push((lib.to_path_buf(), answer.clone()));
    answer
}

fn read_health(lib: &Path) -> IndexHealth {
    let path = lib.join(DB_FILE);
    if !path.is_file() { return IndexHealth::Missing; }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = match Connection::open_with_flags(&path, flags) {
        Ok(conn) => conn,
        Err(e) => return IndexHealth::Unreadable { detail: e.to_string() },
    };
    let schema: i64 = match conn.query_row("SELECT value FROM meta WHERE key='schema'", [], |r| r.get::<_, String>(0)) {
        Ok(v) => v.parse().unwrap_or(0),
        Err(e) => return IndexHealth::Unreadable { detail: e.to_string() },
    };
    if schema != SCHEMA { return IndexHealth::Schema { found: schema, want: SCHEMA }; }
    let count = |sql: &str| -> i64 { conn.query_row(sql, [], |r| r.get(0)).unwrap_or(-1) };
    let guids = count("SELECT count(DISTINCT guid) FROM guid");
    if guids < 0 { return IndexHealth::Unreadable { detail: "guid table unreadable".into() }; }
    if guids == 0 { return IndexHealth::Empty; }
    IndexHealth::Ok {
        guids,
        overrides: count("SELECT count(*) FROM override").max(0),
        migrations: count("SELECT count(*) FROM migration").max(0),
    }
}

/// Does `lib`'s index belong to this mods tree? For the compatibility gate, which runs with **no library active**, so
/// it cannot use `serves` (that asks the active one and would answer false for every library, reporting
/// `mods_index_foreign` about the very tree the index was built from -- scenario 10a of the plan, the false alarm).
///
/// The path the database records answers it without touching the file system. The fallback **lists the tree**, which
/// an open may never do, so only the CLI and the C ABI call this, and only when a game directory is configured.
pub fn index_covers(lib: &Path, mods_dir: &Path) -> bool {
    if installed_db(mods_dir).is_some() { return true; }
    let Some(db) = open(lib) else { return false };
    if !db.built_from.is_empty() && db.built_from == tree_key(mods_dir) { return true; }
    crate::mods::all_zipmods(mods_dir).iter().any(|z| db.knows(&relative(mods_dir, z).to_ascii_lowercase()))
}

/// The active library's index state ( `Missing` when no library is active).
pub fn health() -> IndexHealth {
    match crate::oklib::active_dir() { Some(lib) => health_of(&lib), None => IndexHealth::Missing }
}

#[derive(Default)]
pub struct Index {
    /// every zipmod of the installation, relative to `mods/`, in walk order
    pub archives: Vec<String>,
    /// lower-case GUID -> every archive declaring it, in walk order: (path relative to `mods/`, declared version)
    pub guids: HashMap<String, Vec<(String, String)>>,
    /// lower-case `abdata/...unity3d` -> every archive shipping it, in walk order
    pub overrides: HashMap<String, Vec<String>>,
    /// `(guidOld, migrationType, archive)`: which legacy ids the installation migrates away, and who says so. Two
    /// jobs: telling "this id is gone by design" from "this mod is missing" (so a `StripAll`-ed id does not drown the
    /// real gaps in `OKMODS unanswered`), and placing a `MigrateAll`-ed id on the archive that took it over, which is
    /// how a card written with the pre-migration id still finds its part (`migrated_archive`).
    pub migrations: Vec<(String, String, String)>,
    /// The same entries with every field Sideloader reads (`guidNew`, category, both ids), with the archive that
    /// declares them. Kept **in its own table, with no schema bump** (as `uncensor` was in 2026-11-25): a database
    /// built before this simply has no such table, and the open then behaves exactly as it did -- a bump would make
    /// every existing library read as 0 GUIDs until all three trees rebuilt (the 2026-11-24 incident).
    pub migration_details: Vec<(String, crate::mods::MigrationEntry)>,
    /// `(archive, its UncensorSelector manifests)` for the few archives that declare a body, penis or balls, in walk
    /// order. The third map an open used to build by reading every archive: `mods::uncensor_sources` opened all ~7300
    /// of them for these ~25 answers, twice per original card (the installation's tree and the library's recorded
    /// one), ~1.4 s of CPU and 7300 cold directory touches on a card that needs none of it (2026-11-25).
    pub uncensor: Vec<(String, Vec<String>)>,
    /// `(archive, its manifest GUID, category, the id the mod's own list declares)` for every list row of every
    /// archive. This is what `CompatibilityResolve`'s second step asks (`UniversalAutoResolver.cs:1231`): an item the
    /// card stores with **no** GUID is looked up as "any installed mod declaring that category and that original id".
    /// A card can name an id of a mod it never recorded a GUID for -- the Kaguya eye set is three such ids
    /// (`408:7977`, `408:7978`, `412:9992`), and with no answer the whole catalogue row is missing, which is why her
    /// eyes came out as black blocks (2026-12-17). The open may not scan the tree for this, so it is answered by a
    /// point query on this table. Its own table, no schema bump (as `migration_detail`).
    pub list_slots: Vec<(String, String, i32, i32)>,
}

/// Why every candidate and not the winner: an original card's open does not see the whole installation. It sees its
/// own archives plus the shared mods (`gamefs::NarrowMods`), and the maps it used to build were built over that
/// narrow tree, so the archive that wins there is often not the one that wins across all ~7300. Keeping the global
/// winner only changed six of the twenty-one baseline outfits (2026-11-24). The open picks the first candidate its
/// view actually serves.

/// Walks the tree and reads every archive once: **library build only** (`--oklib shared-ignore`), never an open.
pub fn build(mods_dir: &Path) -> Index {
    build_archives(mods_dir, &crate::mods::all_zipmods(mods_dir), false)
}

fn build_archives(mods_dir: &Path, zips: &[PathBuf], physical: bool) -> Index {
    use rayon::prelude::*;
    // Walk order, not sorted: both maps this replaces let the FIRST archive of the walk win (the override map by
    // `or_insert`, the GUID map by replacing only on a strictly higher rank), so sorting here handed a bundle
    // shipped by two archives to a different one and six original-card outfits came out different.
    type Row = (String, Vec<(String, String)>, Vec<String>, Vec<crate::mods::MigrationEntry>, Vec<String>,
        Vec<(i32, i32)>);
    let rows: Vec<Row> = zips
        .par_iter()
        .map(|zip| {
            let read = || {
                let rel = relative(mods_dir, zip);
                let cat = crate::list::catalog_from_zipmod(zip);
                let mut slots: Vec<_> = cat.entries().map(|e| (e.category_no, e.id)).collect();
                slots.sort_unstable();
                slots.dedup();
                let guids = crate::mods::guids_and_versions_from_zipmod(zip);
                if physical && guids.is_empty() && zip.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("zipmod")) {
                    let message = format!("OKMODS: no readable manifest GUID in {}", zip.display());
                    crate::ffi::ffi_log(1, &message);
                    eprintln!("{message}");
                }
                (rel, guids, crate::mods::zipmod_override_keys(zip),
                    crate::mods::migration_entries_from_zipmod(zip), crate::mods::uncensor_manifest_xmls(zip), slots)
            };
            if physical { crate::gamefs::physical_index_read(read) } else { read() }
        })
        .collect();
    let mut index = Index::default();
    for (rel, guids, overrides, migrations, uncensor, slots) in rows {
        // The archive's manifest GUID as it wrote it; the load order Sideloader resolves in is this string's order
        // (`Sideloader.cs:648` iterates `groupedZipmodsToLoad` `orderby x.Key`, the GUID), so the winner among several
        // archives declaring the same category and id is decided by it -- not by the walk order.
        let own_guid = guids.first().map(|(g, _)| g.clone()).unwrap_or_default();
        for (category, slot) in slots {
            index.list_slots.push((rel.clone(), own_guid.clone(), category, slot));
        }
        if !uncensor.is_empty() { index.uncensor.push((rel.clone(), uncensor)); }
        for entry in migrations {
            index.migrations.push((entry.guid_old.to_ascii_lowercase(), entry.kind.clone(), rel.clone()));
            index.migration_details.push((rel.clone(), entry));
        }
        // **The guid is stored as the mod wrote it.** The column still compares `COLLATE NOCASE`, so an older
        // program reading this index finds the same rows it always did -- but the case is now there to be read, and
        // the open can prefer the archive whose guid matches exactly. The original is case-sensitive here
        // (`UniversalAutoResolver` compares `x.GUID == guid`), and two mods that differ only in case are two mods:
        // `Elysia_hair` (limico, category 121) and `Elysia_Hair` (Solityl, category 122) are different hair, and
        // lower-casing both made the open pick whichever came first -- the card then had no hair at all and nothing
        // said so (2026-12-17).
        for (guid, version) in guids {
            index.guids.entry(guid).or_default().push((rel.clone(), version));
        }
        for name in overrides {
            index.overrides.entry(name).or_default().push(rel.clone());
        }
        index.archives.push(rel);
    }
    index
}

fn relative(mods_dir: &Path, zip: &Path) -> String {
    zip.strip_prefix(mods_dir).unwrap_or(zip).to_string_lossy().replace('\\', "/")
}

/// How a `mods/` folder is named in `meta.mods_dir`: absolute, forward slashes, no trailing one, ASCII-folded.
fn tree_key(mods_dir: &Path) -> String {
    let absolute = std::path::absolute(mods_dir).unwrap_or_else(|_| mods_dir.to_path_buf());
    absolute.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_ascii_lowercase()
}

type InstalledIndexes = RwLock<HashMap<String, Option<Arc<Db>>>>;
static INSTALLED: OnceLock<InstalledIndexes> = OnceLock::new();
fn installed_indexes() -> &'static InstalledIndexes { INSTALLED.get_or_init(Default::default) }
static MANAGED: OnceLock<RwLock<std::collections::HashSet<String>>> = OnceLock::new();

pub(crate) fn installation_managed(mods_dir: &Path) -> bool {
    MANAGED.get().is_some_and(|trees| trees.read().unwrap_or_else(|e| e.into_inner()).contains(&tree_key(mods_dir)))
}

pub(crate) fn installed_cache(mods_dir: &Path) -> Option<PathBuf> {
    use sha2::{Digest, Sha256};
    let base = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("XDG_CACHE_HOME"))
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".cache").into_os_string()))?;
    let identity = format!("{:x}", Sha256::digest(tree_key(mods_dir).as_bytes()));
    Some(PathBuf::from(base).join("OpenKoikatsu").join("mods-index-v1").join(identity))
}

fn current_generation(cache: &Path) -> Option<PathBuf> {
    let name = std::fs::read_to_string(cache.join("current")).ok()?;
    let name = name.trim();
    if !name.strip_prefix("index-").is_some_and(|tail| !tail.is_empty()
        && tail.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-')) {
        return None;
    }
    Some(cache.join(name))
}

/// Published snapshots are immutable: a live SQLite reader can hold the preceding generation on Windows.
pub fn installed_db(mods_dir: &Path) -> Option<Arc<Db>> {
    let key = tree_key(mods_dir);
    if let Some(hit) = installed_indexes().read().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return hit.clone();
    }
    let hit = installed_cache(mods_dir).and_then(|cache| current_generation(&cache))
        .and_then(|dir| Db::open(&dir)).filter(|db| db.built_from == key).map(Arc::new);
    installed_indexes().write().unwrap_or_else(|e| e.into_inner()).entry(key).or_insert(hit).clone()
}

/// The signature (every archive's path, size and time) the reader's own index of this installation was built from;
/// `None` when this process prepared none.
pub(crate) fn installed_signature(mods_dir: &Path) -> Option<String> {
    if !installation_managed(mods_dir) { return None; }
    let db = installed_db(mods_dir)?;
    let conn = db.conn.lock().unwrap_or_else(|e| e.into_inner());
    conn.query_row("SELECT value FROM meta WHERE key='installation_signature'", [], |r| r.get(0)).ok()
}

fn installation_signature(mods_dir: &Path, zips: &[PathBuf]) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    let mut ordered: Vec<_> = zips.iter().collect();
    ordered.sort_unstable();
    let mut hash = Sha256::new();
    for zip in ordered {
        let metadata = std::fs::metadata(zip)?;
        let path = relative(mods_dir, zip);
        hash.update((path.len() as u64).to_le_bytes());
        hash.update(path.as_bytes());
        hash.update(metadata.len().to_le_bytes());
        let since_epoch = metadata.modified()?.duration_since(std::time::UNIX_EPOCH)
            .map_err(std::io::Error::other)?;
        hash.update(since_epoch.as_nanos().to_le_bytes());
    }
    Ok(format!("{:x}", hash.finalize()))
}

/// Run by the reader's index worker, never by a card's index lookup.
pub fn prepare_installation(mods_dir: &Path, force: bool) -> Result<Report, String> {
    let key = tree_key(mods_dir);
    MANAGED.get_or_init(Default::default).write().unwrap_or_else(|e| e.into_inner()).insert(key.clone());
    let result = installed_cache(mods_dir).ok_or_else(|| "No writable user cache directory is configured".to_owned())
        .and_then(|cache| prepare_installation_at(mods_dir, &cache, force));
    if result.is_err() {
        installed_indexes().write().unwrap_or_else(|e| e.into_inner()).insert(key, None);
    }
    result
}

fn prepare_installation_at(mods_dir: &Path, cache: &Path, force: bool) -> Result<Report, String> {
    static BUILD: Mutex<()> = Mutex::new(());
    let _guard = BUILD.lock().unwrap_or_else(|e| e.into_inner());
    let started = std::time::Instant::now();
    let key = tree_key(mods_dir);
    let zips = crate::mods::index_zipmods(mods_dir).map_err(|e| format!("{}: {e}", mods_dir.display()))?;
    let sig = installation_signature(mods_dir, &zips).map_err(|e| format!("{}: {e}", mods_dir.display()))?;
    if !force {
        if let Some(dir) = current_generation(cache) {
            let matches = meta_value(&dir, "installation_signature").as_deref() == Some(sig.as_str());
            if let Some(db) = matches.then(|| Db::open(&dir)).flatten().filter(|db| db.built_from == key) {
                let report = installation_report(&db, zips.len(), started);
                installed_indexes().write().unwrap_or_else(|e| e.into_inner()).insert(key, Some(Arc::new(db)));
                return Ok(report);
            }
        }
    }
    let index = build_archives(mods_dir, &zips, true);
    let name = format!("index-{}-{:x}-{:x}", &sig[..16], std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e| e.to_string())?.as_nanos());
    let generation = cache.join(&name);
    let io_error = |e: std::io::Error| format!("{}: {e}", cache.display());
    std::fs::create_dir_all(&generation).map_err(io_error)?;
    write(&generation, mods_dir, &index)?;
    let conn = Connection::open(generation.join(DB_FILE)).map_err(|e| e.to_string())?;
    conn.execute("INSERT INTO meta VALUES ('installation_signature', ?1)", [&sig]).map_err(|e| e.to_string())?;
    drop(conn);
    let db = Db::open(&generation).ok_or("Cannot open the rebuilt installation index")?;
    let report = installation_report(&db, zips.len(), started);
    let pending = cache.join(format!("{name}.current"));
    std::fs::write(&pending, &name).map_err(io_error)?;
    std::fs::rename(&pending, cache.join("current")).map_err(io_error)?;
    installed_indexes().write().unwrap_or_else(|e| e.into_inner()).insert(key, Some(Arc::new(db)));
    crate::gamefs::bump_generation("installation mods index published");
    let message = format!("OKMODS installed index {} -> {} archives={} guids={} overrides={} in {}ms",
        mods_dir.display(), generation.display(), report.archives, report.guid_rows, report.override_rows, report.millis);
    crate::ffi::ffi_log(1, &message);
    eprintln!("{message}");
    Ok(report)
}

fn installation_report(db: &Db, archives: usize, started: std::time::Instant) -> Report {
    let conn = db.conn.lock().unwrap_or_else(|e| e.into_inner());
    let count = |key| conn.query_row("SELECT value FROM meta WHERE key=?1", [key],
        |r| r.get::<_, String>(0)).ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    Report { archives, guid_rows: count("guid_rows"), override_rows: count("override_rows"),
        millis: started.elapsed().as_millis() as u64 }
}

/// Writes the database into the library, atomically (built beside it, then renamed over). Called by `shared-ignore`
/// and `mods-index`; returns how many GUID and override rows it holds.
pub fn write(lib: &Path, mods_dir: &Path, index: &Index) -> Result<(usize, usize), String> {
    let final_path = lib.join(DB_FILE);
    let building = lib.join(format!("{DB_FILE}.new"));
    for stale in [&building, &lib.join(format!("{DB_FILE}.new-journal"))] { let _ = std::fs::remove_file(stale); }
    let mut conn = Connection::open(&building).map_err(|e| format!("{}: {e}", building.display()))?;
    let err = |e: rusqlite::Error| format!("{}: {e}", building.display());
    // No WAL: the file is read-only once published, and a sidecar -wal/-shm would have to travel with the library.
    conn.pragma_update(None, "journal_mode", "off").map_err(err)?;
    conn.pragma_update(None, "synchronous", "off").map_err(err)?;
    conn.execute_batch(
        "CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
         CREATE TABLE archive(id INTEGER PRIMARY KEY, path TEXT NOT NULL COLLATE NOCASE UNIQUE);
         CREATE TABLE guid(guid TEXT NOT NULL COLLATE NOCASE, version TEXT NOT NULL, archive INTEGER NOT NULL);
         CREATE INDEX guid_lookup ON guid(guid);
         CREATE TABLE override(bundle TEXT NOT NULL COLLATE NOCASE, archive INTEGER NOT NULL);
         CREATE INDEX override_lookup ON override(bundle);
         CREATE TABLE migration(guid_old TEXT NOT NULL COLLATE NOCASE, kind TEXT NOT NULL, archive INTEGER NOT NULL);
         CREATE INDEX migration_lookup ON migration(guid_old);
         CREATE TABLE uncensor(archive INTEGER NOT NULL, xml TEXT NOT NULL);
         CREATE INDEX uncensor_lookup ON uncensor(archive);",
    ).map_err(err)?;
    // `archive.id` IS the walk position, so every query orders candidates by it and no row carries an order of its own.
    let mut ids: HashMap<&str, i64> = HashMap::new();
    let (mut guid_rows, mut override_rows) = (0usize, 0usize);
    {
        let tx = conn.transaction().map_err(err)?;
        {
            let mut archive = tx.prepare("INSERT INTO archive(id, path) VALUES(?1, ?2)").map_err(err)?;
            for (i, rel) in index.archives.iter().enumerate() {
                let id = i as i64 + 1;
                archive.execute(rusqlite::params![id, rel]).map_err(err)?;
                ids.insert(rel.as_str(), id);
            }
            let mut guid = tx.prepare("INSERT INTO guid(guid, version, archive) VALUES(?1, ?2, ?3)").map_err(err)?;
            let mut guids: Vec<_> = index.guids.iter().collect();
            guids.sort_by(|a, b| a.0.cmp(b.0));
            for (name, candidates) in guids {
                for (rel, version) in candidates {
                    let Some(id) = ids.get(rel.as_str()) else { continue };
                    guid.execute(rusqlite::params![name, version, id]).map_err(err)?;
                    guid_rows += 1;
                }
            }
            let mut over = tx.prepare("INSERT INTO override(bundle, archive) VALUES(?1, ?2)").map_err(err)?;
            let mut overrides: Vec<_> = index.overrides.iter().collect();
            overrides.sort_by(|a, b| a.0.cmp(b.0));
            for (bundle, candidates) in overrides {
                for rel in candidates {
                    let Some(id) = ids.get(rel.as_str()) else { continue };
                    over.execute(rusqlite::params![bundle, id]).map_err(err)?;
                    override_rows += 1;
                }
            }
            let mut migration = tx.prepare("INSERT INTO migration(guid_old, kind, archive) VALUES(?1, ?2, ?3)").map_err(err)?;
            for (old, kind, rel) in &index.migrations {
                let Some(id) = ids.get(rel.as_str()) else { continue };
                migration.execute(rusqlite::params![old, kind, id]).map_err(err)?;
            }
            // Its own table, created here rather than in the schema above, so a database written by an older
            // program is still read by this one (no schema bump: see `Index::migration_details`).
            tx.execute_batch(
                "CREATE TABLE IF NOT EXISTS migration_detail(guid_old TEXT NOT NULL COLLATE NOCASE, kind TEXT NOT NULL,
                     guid_new TEXT NOT NULL COLLATE NOCASE, category INTEGER NOT NULL, id_old INTEGER NOT NULL,
                     id_new INTEGER NOT NULL, archive INTEGER NOT NULL);
                 CREATE INDEX IF NOT EXISTS migration_detail_lookup ON migration_detail(guid_old);").map_err(err)?;
            let mut detail = tx.prepare("INSERT INTO migration_detail(guid_old, kind, guid_new, category, id_old, id_new, archive)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)").map_err(err)?;
            for (rel, m) in &index.migration_details {
                let Some(id) = ids.get(rel.as_str()) else { continue };
                detail.execute(rusqlite::params![m.guid_old, m.kind, m.guid_new, m.category, m.id_old, m.id_new, id])
                    .map_err(err)?;
            }
            // Also its own table (no schema bump): an index written before 2026-12-17 has none, and the open then
            // behaves as it did -- `CompatibilityResolve`'s second step simply never fires.
            tx.execute_batch(
                "CREATE TABLE IF NOT EXISTS list_slot(category INTEGER NOT NULL, slot INTEGER NOT NULL,
                     guid TEXT NOT NULL COLLATE NOCASE, archive INTEGER NOT NULL);
                 CREATE INDEX IF NOT EXISTS list_slot_lookup ON list_slot(category, slot);").map_err(err)?;
            let mut slot = tx.prepare("INSERT INTO list_slot(category, slot, guid, archive) VALUES(?1, ?2, ?3, ?4)")
                .map_err(err)?;
            for (rel, guid, category, id) in &index.list_slots {
                let Some(archive) = ids.get(rel.as_str()) else { continue };
                slot.execute(rusqlite::params![category, id, guid, archive]).map_err(err)?;
            }
            drop(slot);
            let mut uncensor = tx.prepare("INSERT INTO uncensor(archive, xml) VALUES(?1, ?2)").map_err(err)?;
            for (rel, xmls) in &index.uncensor {
                let Some(id) = ids.get(rel.as_str()) else { continue };
                for xml in xmls { uncensor.execute(rusqlite::params![id, xml]).map_err(err)?; }
            }
            let mut meta = tx.prepare("INSERT INTO meta(key, value) VALUES(?1, ?2)").map_err(err)?;
            for (k, v) in [
                ("schema", SCHEMA.to_string()),
                ("archives", index.archives.len().to_string()),
                // Which tree it is about, so that `serves` can say yes without listing the tree (see there).
                ("mods_dir", tree_key(mods_dir)),
                ("guid_rows", guid_rows.to_string()),
                ("override_rows", override_rows.to_string()),
                ("migration_rows", index.migrations.len().to_string()),
                ("uncensor_archives", index.uncensor.len().to_string()),
                ("built_at_unix", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs().to_string()).unwrap_or_default()),
                ("tool", "ok-extract --oklib shared-ignore / mods-index".to_string()),
            ] { meta.execute(rusqlite::params![k, v]).map_err(err)?; }
        }
        tx.commit().map_err(err)?;
    }
    conn.execute_batch("ANALYZE; VACUUM;").map_err(err)?;
    drop(conn);
    // Replacing the published file: a reader holding the old one keeps reading it (Windows allows the rename while a
    // read-only handle is open only after the old name is gone, so the old file is removed first).
    let _ = std::fs::remove_file(&final_path);
    std::fs::rename(&building, &final_path).map_err(|e| format!("{}: {e}", final_path.display()))?;
    // The text files this database replaces (2026-11-24), and the per-installation caches before them.
    for stale in ["mods_guids.txt", "mods_overrides.txt"] { let _ = std::fs::remove_file(lib.join(stale)); }
    Ok((guid_rows, override_rows))
}

/// One library's database, opened read-only once per process. `rusqlite::Connection` is `Send` but not `Sync`, and a
/// lookup is microseconds, so one connection behind a mutex is enough for the opens' threads.
pub struct Db { conn: Mutex<Connection>, rows: i64, built_from: String }

impl Db {
    fn open(lib: &Path) -> Option<Db> {
        let path = lib.join(DB_FILE);
        if !path.is_file() { return None; }
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = match Connection::open_with_flags(&path, flags) {
            Ok(conn) => conn,
            Err(e) => { crate::profile::line(format!("OKMODS {}: {e}", path.display())); return None; }
        };
        let schema: i64 = conn.query_row("SELECT value FROM meta WHERE key='schema'", [], |r| r.get::<_, String>(0))
            .ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        if schema != SCHEMA {
            crate::profile::line(format!(
                "OKMODS {} is schema {schema}, this build needs {SCHEMA}: every GUID and override question of an open \
                 goes unanswered until they match, so cards open with their mod parts missing. The index is written by \
                 whichever ok-extract built it, so build first, then write it, and build the UE targets too (they link \
                 their own copy of this code): `cargo build --release --manifest-path Tools/ok-extract/Cargo.toml` -> \
                 `ok-extract <game> --oklib mods-index {}` -> `Build.bat OpenKoikatsuEditor Win64 Development` (and \
                 `OpenKoikatsu`). A build older than the index is the other half of this: rebuild it as well.",
                path.display(), lib.display()));
            return None;
        }
        let rows: i64 = conn.query_row("SELECT count(*) FROM archive", [], |r| r.get(0)).unwrap_or(0);
        let built_from: String = conn.query_row("SELECT value FROM meta WHERE key='mods_dir'", [], |r| r.get(0))
            .unwrap_or_default();
        Some(Db { conn: Mutex::new(conn), rows, built_from })
    }

    /// The `mods/` folder this index was built from (`meta.mods_dir`), as it was named on the machine that built it.
    pub fn built_from(&self) -> &str { &self.built_from }

    /// When this database was built, as `write` recorded it (`meta.built_at_unix`), or 0 when it does not say.
    /// Shown by the reader beside its rebuild button: a rebuild is a thing the user does, and the one thing they
    /// need to decide whether to do it is when it last happened.
    pub fn built_at_unix(&self) -> i64 {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.query_row("SELECT value FROM meta WHERE key='built_at_unix'", [], |r| r.get::<_, String>(0))
            .ok().and_then(|v| v.parse().ok()).unwrap_or(0)
    }

    // A database built before manifests were XML-unescaped stores `a&amp;b` for the GUID cards name `a&b`
    // (`mods::xml_unescape`): the stored form is asked too, so such a database keeps answering without a rebuild.
    /// (archive path, version). `guid_rows_cased` adds the guid as the index stored it, for picking the exact one.
    fn guid_rows(&self, guid: &str) -> Vec<(String, String)> {
        self.guid_rows_cased(guid).into_iter().map(|(_, path, version)| (path, version)).collect()
    }

    /// (stored guid, archive path, version) -- the column compares `COLLATE NOCASE`, so this returns the rows of
    /// every case, and the caller decides which case it wanted.
    fn guid_rows_cased(&self, guid: &str) -> Vec<(String, String, String)> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut st) = conn.prepare_cached(
            "SELECT g.guid, a.path, g.version FROM guid g JOIN archive a ON a.id = g.archive \
             WHERE g.guid IN (?1, ?2) ORDER BY a.id")
        else { return Vec::new() };
        let stored = crate::mods::xml_escaped_form(guid).unwrap_or_else(|| guid.to_string());
        st.query_map([guid, stored.as_str()],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))
            .map(|rows| rows.filter_map(Result::ok).collect()).unwrap_or_default()
    }

    fn override_rows(&self, bundle: &str) -> Vec<String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut st) = conn.prepare_cached(
            "SELECT a.path FROM override o JOIN archive a ON a.id = o.archive WHERE o.bundle = ?1 ORDER BY a.id")
        else { return Vec::new() };
        st.query_map([bundle], |r| r.get::<_, String>(0))
            .map(|rows| rows.filter_map(Result::ok).collect()).unwrap_or_default()
    }

    /// Every migration some installed archive declares for this legacy id: `(migrationType, archive)`, in archive
    /// order. Sideloader's own MigrateData reads them all and lets `StripAll` win, so the caller must see all of them.
    fn migration_rows(&self, guid: &str) -> Vec<(String, String)> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut st) = conn.prepare_cached(
            "SELECT m.kind, a.path FROM migration m JOIN archive a ON a.id = m.archive WHERE m.guid_old IN (?1, ?2) ORDER BY a.id")
        else { return Vec::new() };
        let stored = crate::mods::xml_escaped_form(guid).unwrap_or_else(|| guid.to_string());
        st.query_map([guid, stored.as_str()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map(|rows| rows.filter_map(Result::ok).collect()).unwrap_or_default()
    }

    /// Every `<migrationInfo>` entry about `guid`, with all its fields. **An index written before 2026-12-17 has no
    /// such table and this returns nothing**, which is exactly the behaviour that shipped before: the caller then
    /// applies no Migrate/MigrateAll, rather than reading an empty answer as "there are none".
    fn migration_details(&self, guid: &str) -> Vec<crate::mods::MigrationEntry> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut st) = conn.prepare_cached(
            // A blank `guid_new` is the declaring manifest's own GUID (`Manifest.cs:162-165`); an index written before
            // 2026-12-22 stored it blank, so the substitution is made here too (`mods::migration_entries_from_zipmod`).
            "SELECT m.kind, m.guid_old,
                    CASE WHEN trim(m.guid_new) = '' THEN COALESCE((SELECT MIN(g.guid) FROM guid g WHERE g.archive = m.archive), '')
                         ELSE m.guid_new END,
                    m.category, m.id_old, m.id_new
             FROM migration_detail m JOIN archive a ON a.id = m.archive WHERE m.guid_old IN (?1, ?2) ORDER BY a.id")
        else { return Vec::new() };
        let stored = crate::mods::xml_escaped_form(guid).unwrap_or_else(|| guid.to_string());
        st.query_map([guid, stored.as_str()], |r| Ok(crate::mods::MigrationEntry {
            kind: r.get(0)?, guid_old: r.get(1)?, guid_new: r.get(2)?,
            category: r.get(3)?, id_old: r.get(4)?, id_new: r.get(5)?,
        })).map(|rows| rows.filter_map(Result::ok).collect()).unwrap_or_default()
    }

    /// Every installed archive whose own list declares `category`:`slot`, as `(guid, archive)`. **An index written
    /// before 2026-12-17 has no such table and this returns nothing**, which is the behaviour that shipped before:
    /// `CompatibilityResolve`'s second step then never fires, rather than reading an empty answer as "nobody has it".
    /// Every `Migrate` that moves `category`:`id_old`, with the GUID of the archive that declares it (for load order).
    fn migration_rows_by_old_id(&self, category: i32, id_old: i32) -> Vec<(crate::mods::MigrationEntry, String)> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut st) = conn.prepare_cached(
            "SELECT m.kind, m.guid_old,
                    CASE WHEN trim(m.guid_new) = '' THEN COALESCE((SELECT MIN(g.guid) FROM guid g WHERE g.archive = m.archive), '')
                         ELSE m.guid_new END,
                    m.category, m.id_old, m.id_new,
                    COALESCE((SELECT MIN(g.guid) FROM guid g WHERE g.archive = m.archive), '')
             FROM migration_detail m WHERE m.category = ?1 AND m.id_old = ?2 ORDER BY m.archive")
        else { return Vec::new() };
        st.query_map([category, id_old], |r| Ok((crate::mods::MigrationEntry {
            kind: r.get(0)?, guid_old: r.get(1)?, guid_new: r.get(2)?,
            category: r.get(3)?, id_old: r.get(4)?, id_new: r.get(5)?,
        }, r.get::<_, String>(6)?))).map(|rows| rows.filter_map(Result::ok).collect()).unwrap_or_default()
    }

    fn list_slot_rows(&self, category: i32, slot: i32) -> Vec<(String, String)> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut st) = conn.prepare_cached(
            "SELECT s.guid, a.path FROM list_slot s JOIN archive a ON a.id = s.archive
             WHERE s.category = ?1 AND s.slot = ?2 ORDER BY a.id")
        else { return Vec::new() };
        st.query_map([category, slot], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map(|rows| rows.filter_map(Result::ok).collect()).unwrap_or_default()
    }

    /// `(migrationType, archive)` if some installed archive migrates this legacy id away.
    ///
    /// **Only the kinds that mean the id is gone by design** (`gone_by_design`). The caller reports such an id as
    /// "migrated" instead of telling the user to install the mod, and a bare `Migrate` does not earn that: it moves
    /// one id of one category to one new id, and only when its target is installed -- when it does apply, the card's
    /// resolve already carries the NEW guid and never reaches this question, and when it does not, the id really is
    /// missing. The table held no `Migrate` rows at all until 2026-12-17, so an unfiltered `LIMIT 1` used to mean
    /// the same thing; with those 652 rows now in it, it would have hidden real gaps for every one of them.
    fn migration(&self, guid: &str) -> Option<(String, String)> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut st = conn.prepare_cached(
            "SELECT m.kind, a.path FROM migration m JOIN archive a ON a.id = m.archive
             WHERE m.guid_old IN (?1, ?2) AND m.kind IN ('StripAll', 'MigrateAll') COLLATE NOCASE
             ORDER BY a.id LIMIT 1").ok()?;
        let stored = crate::mods::xml_escaped_form(guid).unwrap_or_else(|| guid.to_string());
        st.query_row([guid, stored.as_str()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).ok()
    }

    /// Every archive that declares an UncensorSelector body/penis/balls, with its manifests: archive path (relative
    /// to `mods/`, lower case) -> the XMLs, in walk order. `None` when this database was built before the table
    /// existed, which is how an older `mods_index.db` keeps working (the caller reads the archives itself, as before)
    /// without the schema -- and every other query of it -- being invalidated.
    fn uncensor_table(&self) -> Option<UncensorIndex> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut st = conn.prepare(
            "SELECT a.path, u.xml FROM uncensor u JOIN archive a ON a.id = u.archive ORDER BY a.id").ok()?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).ok()?;
        let mut parts: HashMap<String, Vec<String>> = HashMap::new();
        for (rel, xml) in rows.filter_map(Result::ok) { parts.entry(rel.to_ascii_lowercase()).or_default().push(xml); }
        // Which archives the database is about, so that "this one declares nothing" (no row, and it must not be read)
        // is told from "the database never saw it" (a zipmod beside the card, which is read). Without this an
        // installation whose mods happen to declare no uncensor part at all would read every archive again.
        let mut known = std::collections::HashSet::new();
        let mut st = conn.prepare("SELECT path FROM archive").ok()?;
        let rows = st.query_map([], |r| r.get::<_, String>(0)).ok()?;
        for rel in rows.filter_map(Result::ok) { known.insert(rel.to_ascii_lowercase()); }
        Some(UncensorIndex { known, parts })
    }

    /// Does the database name this archive (relative to `mods/`)? One indexed lookup.
    fn knows(&self, rel: &str) -> bool {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut st) = conn.prepare_cached("SELECT 1 FROM archive WHERE path = ?1 LIMIT 1") else { return false };
        st.exists([rel]).unwrap_or(false)
    }

    /// Every GUID the installation declares. Only `find_guids(None)` and the reader's start ask for this.
    /// Every archive path the index holds, relative to `mods/`, in index order.
    fn archive_paths(&self) -> Vec<String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut st) = conn.prepare("SELECT path FROM archive ORDER BY id") else { return Vec::new() };
        st.query_map([], |r| r.get::<_, String>(0)).map(|rows| rows.filter_map(Result::ok).collect()).unwrap_or_default()
    }

    pub fn all_guids(&self) -> Vec<String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut st) = conn.prepare("SELECT DISTINCT guid FROM guid ORDER BY guid") else { return Vec::new() };
        st.query_map([], |r| r.get::<_, String>(0))
            .map(|rows| rows.filter_map(Result::ok).map(|g| crate::mods::xml_unescape(&g)).collect()).unwrap_or_default()
    }

    /// `guid<TAB>version<TAB>path relative to mods/`, best archive first per GUID (walk order), for the reader's own
    /// index: it needs the whole map, not one lookup, and this is the one place that reads it whole.
    pub fn guid_table(&self) -> Vec<(String, String, String)> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut st) = conn.prepare(
            "SELECT g.guid, g.version, a.path FROM guid g JOIN archive a ON a.id = g.archive ORDER BY g.guid, a.id")
        else { return Vec::new() };
        st.query_map([], |r| Ok((crate::mods::xml_unescape(&r.get::<_, String>(0)?), r.get::<_, String>(1)?, r.get::<_, String>(2)?)))
            .map(|rows| rows.filter_map(Result::ok).collect()).unwrap_or_default()
    }

    /// **One point query: which archive declares `(category, slot)`** -- `(guid, path relative to mods/)`, best
    /// first in the same order `list_slot_archive_in` uses. For a *diagnostic* that must not ask the card's
    /// catalogue: an OK card answers the catalogue only from what it recorded, and the ids a gap diagnostic asks
    /// about are the ones it recorded nothing for (`outfit_gaps::classify_reasons`, 2026-12-18). The index is the
    /// library's (or the installation's), never the card's, so asking it adds no question to any card.
    /// `of`: only the mod of this GUID; empty: whichever declares it.
    pub fn slot_archive(&self, category: i32, slot: i32, of: &str) -> Option<(String, String)> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut st = conn.prepare("SELECT l.guid, a.path FROM list_slot l JOIN archive a ON a.id = l.archive \
            WHERE l.category = ?1 AND l.slot = ?2 AND (?3 = '' OR l.guid = ?3)").ok()?;
        let mut rows: Vec<(String, String)> = st.query_map(rusqlite::params![category, slot, of],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).ok()?.flatten().collect();
        rows.sort_by(|a, b| guid_order(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
        rows.into_iter().next()
    }
}

/// Opened databases by library path. A module static, not a local one, because `reindex` has to drop the entry it
/// replaced: the handle is kept for the life of the process and would keep answering out of the file it opened.
static OPEN: OnceLock<RwLock<Vec<(PathBuf, Option<Arc<Db>>)>>> = OnceLock::new();
fn open_slot() -> &'static RwLock<Vec<(PathBuf, Option<Arc<Db>>)>> { OPEN.get_or_init(|| RwLock::new(Vec::new())) }

/// The database of a library by path, whether or not it is the active one (the reader asks by path).
pub fn open(lib: &Path) -> Option<Arc<Db>> {
    let slot = open_slot();
    if let Some((_, hit)) = slot.read().unwrap_or_else(|e| e.into_inner()).iter().find(|(p, _)| p == lib) {
        return hit.clone();
    }
    let db = Db::open(lib).map(Arc::new);
    if db.is_none() && !lib.join(DB_FILE).is_file() {
        crate::profile::line(format!(
            "OKMODS {} has no {DB_FILE}: run `ok-extract <game> --oklib mods-index {}`", lib.display(), lib.display()));
    }
    let mut slot = slot.write().unwrap_or_else(|e| e.into_inner());
    slot.retain(|(p, _)| p != lib);
    slot.push((lib.to_path_buf(), db.clone()));
    db
}

/// The active library's database.
pub fn active() -> Option<Arc<Db>> {
    open(&crate::oklib::active_dir()?)
}

/// Is this `mods/` a base library's own (`<lib>/mods`, the shared mods), rather than an installation's? Told by the
/// `oklib.json` beside it, which only a library has.
fn is_library_mods(mods_dir: &Path) -> bool {
    mods_dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("mods"))
        && mods_dir.parent().is_some_and(|p| p.join("oklib.json").is_file())
}

/// **Which `mods/` a question is really about.** Much of an open asks about `<library>/mods`, because the library is
/// what the file gateway has mounted, while the player's mods -- and the index built from them, and the archives the
/// card's view holds -- belong to the installation. Both the database and the visible set have to be chosen for the
/// same tree: redirecting only the database left `guid_archive` filtering the installation's archives against the
/// library's own listing, so a mod placed on the first open of a process came back unplaced on the next one and the
/// card lost its mod parts (拾光: 42 parts, then 25 with the default hair, 2026-12-17).
pub(crate) fn effective_tree(mods_dir: &Path) -> PathBuf {
    match crate::gamefs::fallback_installation() {
        Some(install) if is_library_mods(mods_dir) => install.join("mods"),
        _ => mods_dir.to_path_buf(),
    }
}

/// The libraries whose index may be asked: the active one first, then the ones beside it that have a database.
/// Only folders that already hold a `mods_index.db` are listed, so this opens nothing else.
fn libraries_to_ask() -> Vec<PathBuf> {
    let Some(here) = crate::oklib::active_dir() else { return Vec::new() };
    let mut out = vec![here.clone()];
    if let Some(parent) = here.parent() {
        if let Ok(entries) = std::fs::read_dir(parent) {
            let mut siblings: Vec<PathBuf> = entries.flatten().map(|e| e.path())
                .filter(|p| *p != here && p.join(DB_FILE).is_file()).collect();
            siblings.sort();
            out.extend(siblings);
        }
    }
    out
}

/// **The database to ask about THIS installation's archives** -- the one built from it, whichever library holds it.
///
/// An index belongs to the installation it was built from, not to the library beside it. A Koikatsu 1 card opens
/// from `base_kk1`, while the player's mods (and the index built from them) belong to `base_v1`: asking only the
/// active library would find none of his mods and the card would come out nearly unclothed (2026-12-17). So the
/// right database is chosen by `meta.mods_dir`, and only when none matches does the active one answer -- which is
/// the case the file-name path in `mods::find_guids` is for.
pub fn for_tree(mods_dir: &Path) -> Option<Arc<Db>> {
    static SEEN: OnceLock<RwLock<Vec<(PathBuf, PathBuf, Option<Arc<Db>>)>>> = OnceLock::new();
    let dir = effective_tree(mods_dir);
    if let Some(db) = installed_db(&dir) { return Some(db); }
    if installation_managed(&dir) { return None; }
    let here = crate::oklib::active_dir()?;
    let slot = SEEN.get_or_init(|| RwLock::new(Vec::new()));
    if let Some((_, _, hit)) = slot.read().unwrap_or_else(|e| e.into_inner()).iter()
        .find(|(a, d, _)| *a == here && *d == dir) { return hit.clone(); }
    // **Which tree is really being asked about.** Much of the open asks about `<library>/mods`, because the library is
    // what the file gateway has mounted -- but the player's mods, and the index built from them, belong to the
    // installation the open is using. Keyed on the library's own folder, no index was built from it, so the answer
    // fell back to the active library's: base_kk1's index, which knows nothing of the Sunshine installation, and
    // 拾光's hair mod came back "unanswered" though the player has it (2026-12-17). An installation mounted as a
    // fallback is the tree those questions mean.
    let key = tree_key(&dir);
    let mut answer: Option<Arc<Db>> = None;
    for lib in libraries_to_ask() {
        let Some(db) = open(&lib) else { continue };
        let built_from_this = !db.built_from.is_empty() && db.built_from == key;
        if built_from_this {
            if lib != here {
                crate::profile::line(format!("OKMODS the index of {} is the one built from {} -- asking it about this \
                    card's mods (the library in use is {})", lib.display(), mods_dir.display(), here.display()));
            }
            answer = Some(db);
            break;
        }
        if answer.is_none() { answer = Some(db); }
    }
    let mut slot = slot.write().unwrap_or_else(|e| e.into_inner());
    slot.retain(|(a, d, _)| !(*a == here && *d == dir));
    if slot.len() >= 8 { slot.remove(0); }
    slot.push((here, dir, answer.clone()));
    answer
}

/// The archives `mods_dir` serves right now, relative and lower case: for an original card its narrow view, for a
/// plain installation all of them. Only names are listed (no archive is opened), and the listing is the one
/// `mods::collect_zipmods` already memoizes per fallback generation.
fn view(mods_dir: &Path) -> Arc<std::collections::HashSet<String>> {
    static VIEW: OnceLock<RwLock<Vec<(PathBuf, u64, Arc<std::collections::HashSet<String>>)>>> = OnceLock::new();
    let slot = VIEW.get_or_init(|| RwLock::new(Vec::new()));
    let generation = crate::gamefs::fallback_generation();
    let dir = mods_dir.to_path_buf();
    if let Some((_, _, hit)) = slot.read().unwrap_or_else(|e| e.into_inner()).iter()
        .find(|(p, g, _)| *p == dir && *g == generation) { return hit.clone(); }
    let set: std::collections::HashSet<String> = crate::mods::all_zipmods(mods_dir).iter()
        .map(|z| relative(mods_dir, z).to_ascii_lowercase()).collect();
    let set = Arc::new(set);
    let mut slot = slot.write().unwrap_or_else(|e| e.into_inner());
    slot.retain(|(p, g, _)| !(*p == dir && *g == generation));
    if slot.len() >= 4 { slot.remove(0); }
    slot.push((dir, generation, set.clone()));
    set
}

/// Whether the database that answers about this folder was built from exactly it: one string compare, no file system.
/// Asks `for_tree`, not `active`, so a card opened from another game's library still counts the player's own index
/// as covering his installation (2026-12-17).
fn built_from(mods_dir: &Path) -> bool {
    for_tree(mods_dir).is_some_and(|db| !db.built_from.is_empty() && db.built_from == tree_key(mods_dir))
}

/// Which of the database's archives are there to choose from. `None` means all of them, and that is the normal case:
/// the installation itself with no original card narrowing it. Only then is the listing skipped -- it is a listing of
/// 7296 names whose memo key changes with every card, so asking for it when nothing narrows the view cost every open
/// (the OK cards too, which have nothing to ask the index) about 8% (measured 2026-11-24).
fn visible(mods_dir: &Path) -> Option<Arc<std::collections::HashSet<String>>> {
    if installed_db(mods_dir).is_some() {
        return crate::gamefs::narrow_relative_archives().map(Arc::new);
    }
    if !crate::gamefs::narrow_mods_active() && built_from(mods_dir) { return None; }
    Some(view(mods_dir))
}

/// Which archive declares `guid`, among the ones this view serves, ranked as the tree scan ranked them (a backed
/// archive over an unbacked one, then the higher declared version; walk order breaks a tie). None when the database
/// names none the view has: the caller reports a gap, it never walks the tree.
pub fn guid_archive(mods_dir: &Path, guid: &str) -> Option<PathBuf> {
    // The index built from *this* installation, which need not be the active library's (a KK1 card opens base_kk1
    // while the player's mods are indexed in base_v1) -- and the **same** tree for the visible set below, or the
    // installation's archives get filtered against the library's own listing (see `effective_tree`).
    let mods_dir = &effective_tree(mods_dir);
    let db = for_tree(mods_dir)?;
    debug_assert!(serves(mods_dir) || !available());
    let view = visible(mods_dir);
    guid_archive_with(mods_dir, &db, guid, view.as_deref())
}

/// The GUIDs two or more archives declare: the archive the installation takes (the highest version on disk), and those this open
/// takes with the ranking before 2026-12-24 and now (`guid_archive_ranked`). Diagnostic only (`OK_GUID_DOUBLES`, oklib.rs).
pub fn guid_doubles(mods_dir: &Path) -> Vec<(String, PathBuf, Option<PathBuf>, Option<PathBuf>)> {
    let mods_dir = &effective_tree(mods_dir);
    let Some(db) = for_tree(mods_dir) else { return Vec::new() };
    let view = visible(mods_dir);
    all_guids(mods_dir).into_iter().filter_map(|g| {
        let rows = db.guid_rows_cased(&g.to_ascii_lowercase());
        if rows.len() < 2 { return None; }
        let right = rows.iter().map(|(_, rel, version)| (crate::mods::guid_rank_for(version), mods_dir.join(rel)))
            .filter(|(_, p)| p.is_file()).reduce(|a, b| if b.0 > a.0 { b } else { a })?.1;
        let take = |there| guid_archive_ranked(mods_dir, &db, &g, view.as_deref(), there);
        let (before, now) = (take(false), take(true));
        Some((g, right, before, now))
    }).collect()
}

/// How many rows a table of the library's index holds; `None` when the table does not exist (an index written
/// before a table was added simply has none, which is a different answer from zero rows). Opens the file directly
/// rather than going through the serving checks: this is a question about the file, not about an open.
pub fn table_rows(lib: &Path, table: &str) -> Option<i64> {
    if !table.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') { return None; }
    let conn = rusqlite::Connection::open_with_flags(lib.join(DB_FILE),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0)).ok()
}

/// Every `(category, slot)` of the index that more than one GUID declares, with those GUIDs. The groups where the
/// winner is decided by the comparison rather than by there being only one candidate -- i.e. the only groups where
/// `guid_order` can be wrong. Tool only (it reads the whole table); an open asks `list_slot_archive` for one slot.
pub fn list_slot_contested(lib: &Path) -> Vec<(i32, i32, Vec<String>)> {
    let Ok(conn) = rusqlite::Connection::open_with_flags(lib.join(DB_FILE),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) else { return Vec::new() };
    let Ok(mut st) = conn.prepare("SELECT category, slot, guid FROM list_slot ORDER BY category, slot") else {
        return Vec::new();
    };
    let Ok(rows) = st.query_map([], |r| Ok((r.get::<_, i32>(0)?, r.get::<_, i32>(1)?, r.get::<_, String>(2)?)))
        else { return Vec::new() };
    let mut out: Vec<(i32, i32, Vec<String>)> = Vec::new();
    for row in rows.flatten() {
        match out.last_mut() {
            Some((c, s, guids)) if *c == row.0 && *s == row.1 => {
                if !guids.iter().any(|g| g.eq_ignore_ascii_case(&row.2)) { guids.push(row.2); }
            }
            _ => out.push((row.0, row.1, vec![row.2])),
        }
    }
    out.retain(|(_, _, guids)| guids.len() > 1);
    out
}

/// `list_slot_archive` for a tool: the library's database is opened by path, so no library has to be activated and
/// no view filters the answer. The winner is chosen the same way an open chooses it (load order), and the archive is
/// named under `mods_dir`, whether or not the file is there.
pub fn list_slot_archive_in(lib: &Path, mods_dir: &Path, category: i32, slot: i32) -> Option<(String, PathBuf)> {
    let conn = rusqlite::Connection::open_with_flags(lib.join(DB_FILE),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    let mut st = conn.prepare("SELECT l.guid, a.path FROM list_slot l JOIN archive a ON a.id = l.archive \
        WHERE l.category = ?1 AND l.slot = ?2").ok()?;
    let rows = st.query_map(rusqlite::params![category, slot],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).ok()?;
    let mut rows: Vec<(String, String)> = rows.flatten().collect();
    rows.sort_by(|a, b| guid_order(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
    rows.into_iter().next().map(|(guid, rel)| (guid, mods_dir.join(rel)))
}

/// Every `(category, slot)` the index holds, with the GUIDs declaring it, in one read. For counting a whole
/// collection: `list_slot_archive_in` opens the database per question, which is fine for one card and is not fine
/// for 9,587 of them times forty slots each. Tool use -- an open still asks its own point queries.
pub fn list_slot_map(lib: &Path) -> std::collections::HashMap<(i32, i32), Vec<String>> {
    let mut out: std::collections::HashMap<(i32, i32), Vec<String>> = std::collections::HashMap::new();
    let Ok(conn) = rusqlite::Connection::open_with_flags(lib.join(DB_FILE),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) else { return out };
    let Ok(mut st) = conn.prepare("SELECT category, slot, guid FROM list_slot") else { return out };
    let Ok(rows) = st.query_map([], |r| Ok((r.get::<_, i32>(0)?, r.get::<_, i32>(1)?, r.get::<_, String>(2)?)))
        else { return out };
    for (category, slot, guid) in rows.flatten() {
        let guids = out.entry((category, slot)).or_default();
        if !guids.iter().any(|g| g.eq_ignore_ascii_case(&guid)) { guids.push(guid); }
    }
    for guids in out.values_mut() { guids.sort_by(|a, b| guid_order(a, b)); }
    out
}

/// The load-order comparison, for a tool that wants to compare it with another one.
pub fn guid_order_pub(a: &str, b: &str) -> std::cmp::Ordering { guid_order(a, b) }

/// One `meta` value of the library's index, by key.
pub fn meta_value(lib: &Path, key: &str) -> Option<String> {
    let conn = rusqlite::Connection::open_with_flags(lib.join(DB_FILE),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    conn.query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0)).ok()
}

/// What this installation's `<migrationInfo>` says about `guid`, as a **point query** (no zipmod is opened and the
/// tree is never walked, which is the rule for an open). Empty when the index predates the table or says nothing.
pub fn migration_entries(mods_dir: &Path, guid: &str) -> Vec<crate::mods::MigrationEntry> {
    let mods_dir = &effective_tree(mods_dir);
    let Some(db) = for_tree(mods_dir) else { return Vec::new() };
    db.migration_details(&guid.to_ascii_lowercase())
}

/// Which installed archive answers `category`:`slot` for an item the card stores with **no** GUID
/// (`CompatibilityResolve`'s second step, `UniversalAutoResolver.cs:1231`), as a **point query** -- no zipmod is
/// opened and the tree is never walked, which is the rule for an open. Returns `(guid, archive)`.
///
/// Several archives can declare the same category and id, and the original takes the **first** of
/// `_resolveInfoLookupSlot[slot]`, which is filled in load order -- and load order is
/// `groupedZipmodsToLoad orderby x.Key`, the manifest GUID (`Sideloader.cs:648`), not the order of the tree walk.
/// So the candidates are ordered by that GUID here, with `guid_order` doing the comparison the way the original's
/// `orderby` does. Only an archive this view serves can be the answer; the rest are skipped exactly as
/// `guid_archive` skips them.
pub fn list_slot_archive(mods_dir: &Path, category: i32, slot: i32) -> Option<(String, PathBuf)> {
    let mods_dir = &effective_tree(mods_dir);
    let db = for_tree(mods_dir)?;
    let view = visible(mods_dir);
    let mut rows = db.list_slot_rows(category, slot);
    if std::env::var("OK_DIAG").is_ok() {
        eprintln!("ok-extract: list_slot cat={category} slot={slot} rows={} tree={}",
            rows.len(), mods_dir.display());
    }
    rows.sort_by(|a, b| guid_order(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
    // The view's members are archive paths **relative to `mods/`, lower-cased** -- the same spelling
    // `guid_archive_with` tests. (A `mods/<rel>` key is what `gamefs`'s listing uses; testing the view with one of
    // those matched nothing and turned this step off entirely, 2026-12-17.)
    rows.into_iter()
        .find(|(_, rel)| view.as_ref().is_none_or(|v| v.contains(&rel.to_ascii_lowercase())))
        .map(|(guid, rel)| (guid, mods_dir.join(rel)))
}

/// `list_slot_archive` **without the view's filter**, for the step that decides what the view will hold.
///
/// The filtered one makes "which mod answers this id" depend on "which archives this card's view holds", while the
/// view is built from what this step answers: a circle. Which way it breaks depends only on whether the view
/// happens to be up on the calling thread -- with it up and the archive not in it the candidate is filtered away
/// and the id goes unanswered (`index=None`, measured with a library as root), and with it down the candidate wins
/// and the file is refused a moment later (四宮輝夜 in the packaged reader, `20261217-231700`: `refused to open
/// [DEF] Kaguya eye set.zipmod` at line 897, then `registered id … guid=8246asdf.Kaguya_eye installed=true` at 927,
/// one process, one open). Both faces of one bug.
///
/// So this asks the index alone: the first row in load order, and nothing else decides. The view is then built from
/// the answer (`oklib::card_zipmods`), and the answer is the same whenever it is asked.
///
/// **It does not check that the file is there either.** An `is_file()` guard was tried and taken straight back out:
/// a library's `mods/` is served through `gamefs` from its recorded sources, so the path is not a file on this
/// machine at all and every lookup answered `None` -- `RWBY - RubyRose` went back to 41 parts not because anything
/// was fixed but because nothing resolved (2026-12-17). Whether the archive can be read is the view's business,
/// and a view that refuses one of these says so loudly (`gamefs::narrow_allows_archive`).
pub fn list_slot_archive_unfiltered(mods_dir: &Path, category: i32, slot: i32) -> Option<(String, PathBuf)> {
    let tree = &effective_tree(mods_dir);
    let db = for_tree(tree)?;
    let mut rows = db.list_slot_rows(category, slot);
    rows.sort_by(|a, b| guid_order(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
    let (guid, rel) = rows.into_iter().next()?;
    // **Named where the file actually is.** `effective_tree` maps a library's `mods/` to the installation's for the
    // *question*, and the index's paths are relative to that tree -- but the archive may be readable in only one of
    // them: a library serves its `mods/` from recorded sources, and `base_v1/shared_mods.txt` covers 25 archives
    // under `Sideloader Modpack` and none under `KKSImportedMods`. Naming the library's copy of an archive it does
    // not hold loses the part **silently**: no refusal, nothing to grep (`RWBY - YangXiaoLong`'s accessory 4,
    // `122/546` of `[Nyako]Bronya Star-rail`, whose row has four meshes, 2026-12-18).
    let in_tree = tree.join(&rel);
    if in_tree.is_file() { return Some((guid, in_tree)); }
    let asked = mods_dir.join(&rel);
    if asked.is_file() { return Some((guid, asked)); }
    // Neither is a file on this machine: a library's own `mods/` is virtual, so the path that the open's own file
    // gateway understands is the one under the tree the question was asked about.
    Some((guid, in_tree))
}

/// `CompatibilityResolve`'s migration step (`UniversalAutoResolver.cs:1252`): when no installed mod declares a bare
/// id, `GetMigrationInfo(id).FirstOrDefault(x.Category == category)` -- the first migration in **load order** (the
/// declaring mod's manifest GUID, `guid_order`) that moves this category's id -- and then the new GUID's row for the
/// new id. Returns `(guid_new, id_new)` of that first migration; whether its target is installed is the caller's
/// question (`list_slot_archive_unfiltered` for the new id, filtered to that GUID), exactly as the original only
/// stops at the first migration and then asks `TryGetResolutionInfo(IDNew, property, category, GUIDNew)`.
pub fn first_migration_of_id(mods_dir: &Path, category: i32, id_old: i32) -> Option<(String, i32)> {
    let tree = &effective_tree(mods_dir);
    let db = for_tree(tree)?;
    let mut rows = db.migration_rows_by_old_id(category, id_old);
    // Only a `Migrate` carries an old id (a `MigrateAll`/`StripAll` row has none to compare).
    rows.retain(|(m, _)| m.kind.eq_ignore_ascii_case("Migrate"));
    rows.sort_by(|a, b| guid_order(&a.1, &b.1));
    rows.into_iter().next().map(|(m, _)| (m.guid_new, m.id_new))
}

/// The archive of `guid` that declares `category`:`slot` (`TryGetResolutionInfo(slot, property, category, guid)`),
/// unfiltered like `list_slot_archive_unfiltered`.
pub fn list_slot_archive_of_guid(mods_dir: &Path, category: i32, slot: i32, guid: &str) -> Option<(String, PathBuf)> {
    let tree = &effective_tree(mods_dir);
    let db = for_tree(tree)?;
    let (found, rel) = db.list_slot_rows(category, slot).into_iter().find(|(g, _)| g.trim().eq_ignore_ascii_case(guid.trim()))?;
    let in_tree = tree.join(&rel);
    if in_tree.is_file() { return Some((found, in_tree)); }
    let asked = mods_dir.join(&rel);
    if asked.is_file() { return Some((found, asked)); }
    Some((found, in_tree))
}

/// Every GUID the index says declares this slot, in load order, whether or not the view holds its archive.
/// `list_slot_archive` answers "which archive would be used"; this answers "who else claims this id", which is what
/// tells a bare id that **a mod the card itself names** already declares it -- and then nothing should be
/// redirected, because the card's own mod is the one the player saw (2026-12-17: redirecting `RWBY - RubyRose`'s
/// back hair, id 101/3045, at the index's load-order winner cost her all five `hair_b` meshes).
pub fn list_slot_guids(mods_dir: &Path, category: i32, slot: i32) -> Vec<String> {
    let mods_dir = &effective_tree(mods_dir);
    let Some(db) = for_tree(mods_dir) else { return Vec::new() };
    let mut rows = db.list_slot_rows(category, slot);
    rows.sort_by(|a, b| guid_order(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
    let mut out: Vec<String> = Vec::new();
    for (guid, _) in rows {
        if !out.iter().any(|g| g.eq_ignore_ascii_case(&guid)) { out.push(guid); }
    }
    out
}

/// The order Sideloader loads mods in: its `orderby x.Key` over the manifest GUID. LINQ orders strings with
/// `Comparer<string>.Default`, which is **culture-aware**, not ordinal -- and the difference is not academic here:
/// ordinal puts every upper-case GUID (`BP…`, `NGNL…`, `SAC…`) ahead of every lower-case one (`com.…`), while the
/// culture comparison folds case and weights `.` and `_` differently. On Windows the system's own
/// `CompareStringEx` with the invariant locale is the same family of comparison, so it is asked directly rather
/// than approximated. It is still not a promise of equality: the original runs on Unity's Mono, whose collation
/// tables are its own. Off Windows (no such API) the fallback is case-insensitive-then-ordinal, which keeps the
/// case folding -- the part of the difference that actually moves winners.
fn guid_order(a: &str, b: &str) -> std::cmp::Ordering {
    #[cfg(windows)]
    {
        if let Some(o) = compare_string_ex(a, b) { return o; }
    }
    a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b))
}

#[cfg(windows)]
fn compare_string_ex(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    // kernel32's CompareStringEx, declared here rather than pulling in a windows crate for one call.
    #[link(name = "kernel32")]
    extern "system" {
        fn CompareStringEx(locale: *const u16, flags: u32, s1: *const u16, n1: i32, s2: *const u16, n2: i32,
            version: *const core::ffi::c_void, reserved: *const core::ffi::c_void, param: isize) -> i32;
    }
    let wide = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
    let (wa, wb) = (wide(a), wide(b));
    // LOCALE_NAME_INVARIANT is the empty string; flags 0 = the plain comparison LINQ's default comparer makes.
    let locale: [u16; 1] = [0];
    let r = unsafe {
        CompareStringEx(locale.as_ptr(), 0, wa.as_ptr(), wa.len() as i32, wb.as_ptr(), wb.len() as i32,
            std::ptr::null(), std::ptr::null(), 0)
    };
    match r {
        1 => Some(std::cmp::Ordering::Less),
        2 => Some(std::cmp::Ordering::Equal),
        3 => Some(std::cmp::Ordering::Greater),
        _ => None, // 0 = the call failed; the caller falls back rather than inventing an order
    }
}

/// The choice itself, with the index handle given: `guid_archive` finds the handle, this picks the archive.
fn guid_archive_with(mods_dir: &Path, db: &Db, guid: &str, view: Option<&std::collections::HashSet<String>>)
    -> Option<PathBuf> {
    guid_archive_ranked(mods_dir, db, guid, view, crate::profile::var("OK_GUID_ABSENT_FIRST").as_deref() != Ok("1"))
}
/// `there_first`: an archive this open can read comes before one it cannot, whatever else speaks for that one. Two archives
/// declare `Kafkamod_Cetol`; of the older, which no view of a conversion holds, nothing is recorded, so it ranked as a backed
/// one over the newer the card had been given, and was then dropped as no file: C034 made again lost her hair (2026-12-24).
/// `OK_GUID_ABSENT_FIRST=1` ranks as before.
fn guid_archive_ranked(mods_dir: &Path, db: &Db, guid: &str, view: Option<&std::collections::HashSet<String>>, there_first: bool)
    -> Option<PathBuf> {
    // **Exactly this guid first.** The original compares case-sensitively (`UniversalAutoResolver`:
    // `x.GUID == guid`), and two mods whose ids differ only in case are two different mods. The column compares
    // `COLLATE NOCASE`, so the query returns both, and the exact one wins; only when nothing matches exactly do the
    // others stand in, with a line saying so, because a part drawn from the wrong mod still beats no part at all.
    // (An index built before 2026-12-17 holds every guid lower-cased, so an id with any upper case takes the
    // fallback every time: rebuild it with `ok-extract <game> --oklib mods-index <library>`.)
    let rows = db.guid_rows_cased(&guid.to_ascii_lowercase());
    let exact: Vec<(String, String)> = rows.iter().filter(|(stored, _, _)| stored == guid)
        .map(|(_, path, version)| (path.clone(), version.clone())).collect();
    let candidates: Vec<(String, String)> = if exact.is_empty() {
        let others: Vec<String> = rows.iter().map(|(stored, _, _)| stored.clone()).collect();
        if !others.is_empty() && others.iter().any(|s| s != guid) {
            crate::profile::line(format!("OKMODS guid case: the card asks for `{guid}` and no archive declares it \
                with that spelling; using {} instead. Two ids that differ only in case are two different mods, so \
                this may be the wrong one. If the index is older than 2026-12-17 it stored every id in lower case: \
                rebuild it with `ok-extract <game> --oklib mods-index <library>`.", others.join(", ")));
        }
        rows.into_iter().map(|(_, path, version)| (path, version)).collect()
    } else {
        exact
    };
    // A card written before an installed mod took the id over asks for the id the card has. Sideloader migrates it:
    // `MigrateAll` moves it to the archive that declares the migration (so that archive serves the part), while
    // `StripAll` deletes it by design and must stay unplaced. Nothing else is consulted -- the tree is never walked
    // on an open -- and the migration only answers an id no archive declares itself (2026-11-27: 128 of the index's
    // 219 migration rows are MigrateAll, and 89 catalogue rows this machine seemed to lack are such ids).
    if candidates.is_empty() {
        return migrated_archive(mods_dir, db, guid, view);
    }
    let mut best: Option<((bool, crate::mods::GuidRank), String)> = None;
    let there_first = there_first && candidates.len() > 1;
    for (rel, version) in candidates {
        let hidden = view.is_some_and(|v| !v.contains(&rel.to_ascii_lowercase()));
        let path = mods_dir.join(&rel);
        // OK_GUID_TRACE=<guid>: which archives were there to choose from, and why one was not taken.
        if std::env::var("OK_GUID_TRACE").is_ok_and(|g| g.eq_ignore_ascii_case(guid)) {
            crate::profile::line(format!("OKMODS guid trace {guid} version={version} hidden={hidden} file={} view={:?} {}",
                crate::gamefs::is_file(&path), view.map(|v| v.len()), path.display()));
        }
        if hidden { continue; }
        if installation_managed(mods_dir) && !path.is_file() { continue; }
        let unbacked = crate::gamefs::library_zips_unbacked(std::slice::from_ref(&path)).first().copied().unwrap_or(false);
        let rank = (!there_first || crate::gamefs::is_file(&path), crate::mods::guid_rank_with(unbacked, &version));
        if best.as_ref().is_none_or(|(cur, _)| rank > *cur) { best = Some((rank, rel)); }
    }
    best.map(|(_, rel)| mods_dir.join(rel))
}

/// Where a legacy id goes: the first archive, in archive order, that declares `MigrateAll` for it and that this view
/// serves. `None` when a `StripAll` exists for the id (that wins, as in native MigrateData), when no archive migrates
/// it, or when the only ones that do are outside the view.
fn migrated_archive(mods_dir: &Path, db: &Db, guid: &str, view: Option<&std::collections::HashSet<String>>)
    -> Option<PathBuf> {
    let rows = db.migration_rows(&guid.to_ascii_lowercase());
    if rows.iter().any(|(kind, _)| kind.eq_ignore_ascii_case("StripAll")) { return None; }
    rows.into_iter().find(|(kind, rel)| kind.eq_ignore_ascii_case("MigrateAll")
        && view.is_none_or(|v| v.contains(&rel.to_ascii_lowercase())))
        .map(|(_, rel)| mods_dir.join(rel))
}

/// Which archive replaces `bundle` (a lower-case `abdata/...unity3d` path): the first of this view's archives in
/// walk order, as `build_override_index`'s `or_insert` chose.
pub fn override_archive(mods_dir: &Path, bundle: &str) -> Option<PathBuf> {
    let mods_dir = &effective_tree(mods_dir);
    let db = for_tree(mods_dir)?;
    let candidates = db.override_rows(&bundle.to_ascii_lowercase());
    let view = visible(mods_dir);
    candidates.into_iter().find(|rel| view.as_ref().is_none_or(|v| v.contains(&rel.to_ascii_lowercase())))
        .map(|rel| mods_dir.join(rel))
}

/// **Every** archive the index says carries this bundle, in archive order and without the view's filter: the
/// question "is this asset installed at all on this machine", which decides whether a list row that names it can
/// ever be worn. `override_archive` answers "which one would be used here" and is filtered by the card's view, so
/// it cannot answer that one.
///
/// The table is not only about replacing vanilla paths -- a mod's own new bundle is in it too (checked against
/// `abdata/chara/mt_nip_ngnl.unity3d`, 2026-12-18), which is what makes "not in this table" mean "not installed".
pub fn bundle_archives(mods_dir: &Path, bundle: &str) -> Vec<PathBuf> {
    let mods_dir = &effective_tree(mods_dir);
    let Some(db) = for_tree(mods_dir) else { return Vec::new() };
    db.override_rows(&bundle.to_ascii_lowercase()).into_iter().map(|rel| mods_dir.join(rel)).collect()
}

/// `bundle_archives` for a tool: the library's database is opened by path, because `for_tree` picks among the
/// libraries the ACTIVE one knows (`libraries_to_ask` starts at `oklib::active_dir()`) and a plain CLI run has
/// none active -- so it found no database at all and answered "no archive carries it" for every bundle, including
/// ones the table does hold (2026-12-18, caught by asking for a bundle known to be in it).
pub fn bundle_archives_in(lib: &Path, mods_dir: &Path, bundle: &str) -> Vec<PathBuf> {
    let Ok(conn) = rusqlite::Connection::open_with_flags(lib.join(DB_FILE),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) else { return Vec::new() };
    let Ok(mut st) = conn.prepare("SELECT a.path FROM override o JOIN archive a ON a.id = o.archive \
        WHERE o.bundle = ?1 ORDER BY a.id") else { return Vec::new() };
    let rows = st.query_map([bundle.to_ascii_lowercase()], |r| r.get::<_, String>(0));
    rows.map(|rows| rows.flatten().map(|rel| mods_dir.join(rel)).collect()).unwrap_or_default()
}

/// What the index says about UncensorSelector parts: which archives it is about at all (`known`, relative to `mods/`,
/// lower case) and, of those, which declare a body/penis/balls with their manifests in walk order (`parts`).
pub struct UncensorIndex {
    pub known: std::collections::HashSet<String>,
    pub parts: HashMap<String, Vec<String>>,
}

impl UncensorIndex {
    /// The archive's UncensorSelector manifests, or `None` when the index cannot answer for it (then the caller reads
    /// that one archive). An empty `Vec` is an answer: this archive declares nothing.
    pub fn get(&self, rel: &str) -> Option<&[String]> {
        match self.parts.get(rel) {
            Some(xmls) => Some(xmls),
            None => self.known.contains(rel).then_some(&[] as &[String]),
        }
    }
}

/// The UncensorSelector declarations of the archives the active library's index knows, for `mods::uncensor_sources`:
/// archive path relative to `mods/` (lower case) -> its manifests, in walk order. Read whole, once per process -- it
/// is about 25 rows, while the question it answers used to open every archive of the tree. `None`: no library active,
/// a database that does not serve this tree, or one built before the table existed (then the caller reads the
/// archives itself). An archive the map does not name is **not** "declares nothing": the caller still reads that one
/// (a zipmod beside the card is in the view and not in the index).
pub fn uncensor_manifests(mods_dir: &Path) -> Option<Arc<UncensorIndex>> {
    static SEEN: OnceLock<RwLock<Vec<(PathBuf, Option<Arc<UncensorIndex>>)>>> = OnceLock::new();
    // An empty value is not "set": a measurement script that exports `OK_NO_UNCENSOR_INDEX=""` for the A side would
    // otherwise take the fallback on both sides and the gate would compare the old path with itself (it did, on the
    // first run of 2026-11-25 -- 21/21 and 42/42 "identical" while neither side used the index).
    if std::env::var_os("OK_NO_UNCENSOR_INDEX").is_some_and(|v| !v.is_empty()) { return None; }
    let lib = crate::oklib::active_dir()?;
    // **The table of the index built from THIS tree**, which need not be the active library's. Keyed on the active
    // library it read base_kk1's (there is none), returned None, and the caller then opened every archive of the
    // installation to read its manifests: 7,357 of them on one Koikatsu 1 card -- the 169-second walk by another
    // door, through `classify` -> `uncensor_guid_known` (2026-12-17).
    // Keyed by the tree the answer is really about (`effective_tree`), not by the path asked with: keyed by the
    // latter, `<lib>/mods` kept whichever installation happened to be mounted when it was first asked, and the same
    // card read as "its body is installed" or "default body" depending on which card ran before it (2026-12-17).
    let key = effective_tree(mods_dir);
    if !serves(&key) { return None; }
    let slot = SEEN.get_or_init(|| RwLock::new(Vec::new()));
    if let Some((_, hit)) = slot.read().unwrap_or_else(|e| e.into_inner()).iter().find(|(p, _)| *p == key) {
        return hit.clone();
    }
    let table = for_tree(&key).and_then(|db| db.uncensor_table()).map(Arc::new);
    if table.is_none() {
        crate::profile::line(format!("OKMODS {} has no uncensor table: rerun `ok-extract <game> --oklib mods-index {}` \
            so an open need not read every archive's manifest", lib.display(), lib.display()));
    }
    // **A "there is none" is not remembered.** It costs one index lookup to ask again, and remembering it made one
    // question asked at the wrong moment -- before the installation was mounted, say -- the answer every later card
    // got: a card whose body is installed came out with the default body because the card before it had filled this
    // slot with None (2026-12-17).
    if table.is_some() {
        let mut slot = slot.write().unwrap_or_else(|e| e.into_inner());
        slot.retain(|(p, _)| *p != key);
        slot.push((key, table.clone()));
    }
    table
}

/// The archive **file names** (lower case) the index records for each of these GUIDs -- for a tree the index was
/// **not** built from.
///
/// On another machine the same mod normally sits under a different folder, so the recorded relative path is worth
/// nothing there; the file name usually still is. The caller lists that tree's names (a listing opens nothing) and
/// opens only the archives whose name matches, then checks that the manifest really declares the GUID -- a name is a
/// hint, never the answer.
///
/// Without this, finding a card's mods on a foreign tree meant opening every archive in it to read its manifest: the
/// fake installation in `oklib::narrow_view_tests` had its 300 unrelated archives opened 600 times (2026-12-17).
/// A GUID the index does not know yields nothing, and that is the end of it: a missing mod is a missing part, not a
/// reason to go looking through everything.
pub fn indexed_names_for(mods_dir: &Path, wanted: &std::collections::HashSet<String>) -> HashMap<String, Vec<String>> {
    let Some(db) = for_tree(mods_dir) else { return HashMap::new() };
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    for guid in wanted {
        let key = guid.to_ascii_lowercase();
        let mut names: Vec<String> = db.guid_rows(&key).into_iter()
            .filter_map(|(rel, _)| rel.rsplit('/').next().map(|n| n.to_ascii_lowercase())).collect();
        if names.is_empty() {
            // The same rule as `migrated_archive`: StripAll wins and leaves the id unplaced; MigrateAll hands it to
            // the archive that declares the migration.
            let rows = db.migration_rows(&key);
            if !rows.iter().any(|(kind, _)| kind.eq_ignore_ascii_case("StripAll")) {
                names = rows.into_iter().filter(|(kind, _)| kind.eq_ignore_ascii_case("MigrateAll"))
                    .filter_map(|(_, rel)| rel.rsplit('/').next().map(|n| n.to_ascii_lowercase())).collect();
            }
        }
        names.dedup();
        if !names.is_empty() { out.insert(key, names); }
    }
    out
}

/// **The archives of an installation, by file name, from its index instead of a walk of its tree.** `(file name lower
/// case, absolute path)`, for `gamefs::resolve_mod_archive`, which has to find `mods/<file name>` (how the library
/// records a card's zipmod) somewhere under the installation's `mods/`. It walked the whole tree for that, once per
/// process: 0.4 s of every reader's first card (2026-12-22, `fallback_source` 414 ms x156 in ai_内衣's open, 9 ms on
/// the next card). Only an index **built from this very tree** answers (`built_from`); any other gets `None` and the
/// caller keeps its walk.
pub fn archive_files_of(mods_dir: &Path) -> Option<Arc<Vec<(String, PathBuf)>>> {
    static MEMO: OnceLock<RwLock<Vec<(String, Arc<Vec<(String, PathBuf)>>)>>> = OnceLock::new();
    let key = tree_key(mods_dir);
    let memo = MEMO.get_or_init(Default::default);
    if let Some((_, hit)) = memo.read().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, _)| *k == key) { return Some(hit.clone()); }
    let db = for_tree(mods_dir)?;
    if db.built_from.is_empty() || db.built_from != key { return None; }
    let list = Arc::new(archive_files_in(&db, mods_dir));
    let mut memo = memo.write().unwrap_or_else(|e| e.into_inner());
    if memo.len() >= 4 { memo.remove(0); }
    memo.push((key, list.clone()));
    Some(list)
}

/// `(file name lower case, mods_dir/<path>)` for every archive of `db`, in index (walk) order.
fn archive_files_in(db: &Db, mods_dir: &Path) -> Vec<(String, PathBuf)> {
    db.archive_paths().into_iter().filter_map(|rel| {
        let name = rel.rsplit('/').next()?.to_ascii_lowercase();
        Some((name, mods_dir.join(&rel)))
    }).collect()
}

/// Every GUID the active library's installation declares, for the one caller that wants them all.
pub fn all_guids(mods_dir: &Path) -> Vec<String> {
    for_tree(mods_dir).map(|db| db.all_guids()).unwrap_or_default()
}

/// Whether the active library carries the database at all, so a caller can tell "not named" (a gap) from "no index".
/// Is there a usable index for **this installation**, in whichever library holds it? `available` asks only about the
/// active library, which is the wrong question once a card opens from another game's library (2026-12-17).
pub fn usable_for_tree(mods_dir: &Path) -> bool { for_tree(mods_dir).is_some_and(|db| db.rows > 0) }

pub fn available() -> bool {
    active().is_some_and(|db| db.rows > 0)
}

/// Whether the database is about *this* tree: at least one archive the view serves is named in it. An index belongs
/// to the installation its library was built from, so it may not be used to answer about -- or to refuse a walk of --
/// some other tree: a second installation, or the temporary trees the tests build (which is what caught this:
/// `mods::migration_tests::duplicate_guid_prefers_highest_manifest_version` got None because a library another test
/// had left active made this path answer about a tree the index knows nothing about).
///
/// The answer is normally the path the database records (`meta.mods_dir`): one string compare, no file system at all.
/// Asking the view instead means **listing** the tree, and the memo would not even hold, because its key is the
/// fallback generation and that changes with every card -- so an OK card's open, which has nothing to ask the index,
/// paid a listing of all 7296 names anyway (+7% over the six OK baselines, measured 2026-11-24). The listing is only
/// the fallback, for a tree at some other path (a moved installation, the tests' temporary trees), memoized as before.
pub fn serves(mods_dir: &Path) -> bool {
    static SERVES: OnceLock<RwLock<Vec<(PathBuf, u64, bool)>>> = OnceLock::new();
    let Some(db) = for_tree(mods_dir) else { return false };
    if built_from(mods_dir) { return true; }
    if db.rows == 0 { return false; }
    let slot = SERVES.get_or_init(|| RwLock::new(Vec::new()));
    let generation = crate::gamefs::fallback_generation();
    let dir = mods_dir.to_path_buf();
    if let Some((_, _, hit)) = slot.read().unwrap_or_else(|e| e.into_inner()).iter()
        .find(|(p, g, _)| *p == dir && *g == generation) { return *hit; }
    let answer = view(mods_dir).iter().any(|rel| db.knows(rel));
    let mut slot = slot.write().unwrap_or_else(|e| e.into_inner());
    slot.retain(|(p, g, _)| !(*p == dir && *g == generation));
    if slot.len() >= 4 { slot.remove(0); }
    slot.push((dir, generation, answer));
    answer
}

/// What a rebuild did. `seconds` is the walk and the write, not the caller's own work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    pub archives: usize,
    pub guid_rows: usize,
    pub override_rows: usize,
    pub millis: u64,
}

/// Rebuild `<lib>/mods_index.db` from the installation's `mods/` **while the process keeps running**, so that a mod
/// installed just now can be used without restarting: the one thing the CLI route cannot do for a reader that is
/// already open.
///
/// The whole tree, never part of it. `archive.id` IS the walk position and every query ranks candidates by it
/// (`write`), so a row cannot be inserted in the middle: that would push every later archive's rank along, and rank
/// decides which archive serves a bundle two of them ship (keeping only the global winner changed six outfits,
/// 2026-11-24). This is the "an index keyed on position" family, and the answer is to rebuild, not to patch.
///
/// Three things in this process remember the old answer, and all three are dropped here:
///   * this module's `OPEN` handle on that library's file (`forget`);
///   * the view listing (`view`) and the synthesized tree's walk memo (`mods::collect_zipmods`), both keyed on the
///     fallback generation, so one bump settles both;
///   * nothing for the four per-archive readers: `gamefs::zip_memo` keys a real file on its path, length and
///     modification time, so a new or changed archive has a new key already.
/// Writing is unchanged and was already atomic (`write` builds `.new` and renames over), so a reader holding the old
/// handle keeps reading the old file until it is dropped -- which is what `forget` is for.
pub fn reindex(lib: &Path, mods_dir: &Path) -> Result<Report, String> {
    if !mods_dir.is_dir() { return Err(format!("{} is not a directory", mods_dir.display())); }
    if !lib.join("oklib.json").is_file() { return Err(format!("{} is not an OK base library", lib.display())); }
    // The reads have to come off the disk. With a library active the file gateway is replaying, and for a path inside
    // its root it would answer from the records -- rebuilding the index out of the very file it is replacing, with a
    // result that looks entirely normal. A real installation's `mods/` is outside the library, so this refuses only
    // the case that would be wrong. (`write_mods_index`'s debug_assert says "no library active", which is the
    // stricter rule the CLI can afford; a reader cannot, because reopening a library costs its whole source index.)
    if crate::gamefs::replay_serves(mods_dir) {
        return Err(format!("{} is inside the active library's root: a rebuild there would read the library's own \
            records instead of the installation", mods_dir.display()));
    }
    let started = std::time::Instant::now();
    let zips = crate::mods::index_zipmods(mods_dir).map_err(|e| format!("{}: {e}", mods_dir.display()))?;
    let index = build_archives(mods_dir, &zips, true);
    // The walk first, the handle let go second, and in this order for a measured reason: Windows refuses to replace a
    // file this process still has open (`write` deletes the old one, then renames `.new` over it), so with the handle
    // alive the rebuild ends in `os error 5` -- loud, but the rebuild has not happened. Letting go after the walk
    // instead of before it keeps that gap at a few milliseconds rather than the whole walk (21 s on this machine),
    // during which an open asking the index would reopen the file and put the handle back.
    let sole = forget(lib);
    let (guid_rows, override_rows) = write(lib, mods_dir, &index).map_err(|e| if sole { e } else {
        format!("{e} -- and this process was still holding the database open when it tried to replace it, so that is             the first thing to look at: a rebuild has to happen between card opens, not during one")
    })?;
    // The two per-installation caches the database replaced, if an older build left them behind.
    for stale in [".ok_tree_guid_index.bin", ".ok_override_index.tsv"] { let _ = std::fs::remove_file(mods_dir.join(stale)); }
    crate::gamefs::bump_generation("mods index rebuilt");
    let report = Report { archives: index.archives.len(), guid_rows, override_rows, millis: started.elapsed().as_millis() as u64 };
    crate::profile::line(format!(
        "OKMODS reindex {} archives={} guids={guid_rows} overrides={override_rows} in {}ms from {}",
        DB_FILE, report.archives, report.millis, mods_dir.display()));
    Ok(report)
}

/// Drop the handle on a library's database so the next ask opens the file that is there now. Called by `reindex`; on
/// its own it is how a test shows the handle is what was stale.
///
/// Returns whether this was the last reference to it. False means somebody is holding an `Arc<Db>` of their own -- a
/// card open in flight -- and the file cannot be replaced while they do, so the caller can say which of the two
/// things went wrong instead of only passing on "access denied". Callers normally hold one for the length of one
/// query (`active()` clones and drops), so between opens this is true.
pub fn forget(lib: &Path) -> bool {
    let mut slot = open_slot().write().unwrap_or_else(|e| e.into_inner());
    let taken: Vec<_> = slot.iter().position(|(p, _)| p == lib).map(|i| slot.remove(i)).into_iter().collect();
    taken.into_iter().all(|(_, db)| db.is_none_or(|db| Arc::strong_count(&db) == 1))
}

/// An open must never read the whole mods tree: true while a library is active and this tree is the one its index is
/// about -- the reader, the packaged game and the benches -- or while a library is active and carries no index at
/// all, which is the case the user has to fix (`mods-index`) and must not be papered over by a walk. The
/// conversion commands that *build* the library have no library active and walk as before.
pub fn tree_scan_forbidden(mods_dir: &Path) -> bool {
    installation_managed(&effective_tree(mods_dir))
        || crate::oklib::active_dir().is_some() && (serves(mods_dir) || !available())
}

/// The cap on `refuse`'s lines, and the reset point: a budget that ran out silently reads exactly like "this card
/// has nothing more to report". Card 01 alone used all 20 and every card opened after it in the same process said
/// nothing, which was taken for "only the first card reports" (B 線 2026-12-04). Reset per card by the open, and
/// when the cap is reached, say so with the number suppressed instead of going quiet.
/// Returns how many of the previous card's refusals the cap swallowed (0 when none), for the test.
/// Every mod id this card's open could not place, **including the ones asked for after the resolve list** -- the
/// per-item questions (a Material Editor shader's mod, an item's own archive) that come later in the open. The
/// reader's 「缺少 N 個 mod」 has to be all of them or it is not an answer to what the user is looking at
/// (2026-12-17); `card_absent_mods` takes the union and then drops what is not a mod to go looking for (a StripAll-ed
/// legacy id, an UncensorSelector part) through `classify`.
static UNANSWERED: Mutex<Option<std::collections::BTreeSet<String>>> = Mutex::new(None);
/// **Whose list it is**: the `CardInfo::source_digest` of the card whose open began it (`begin_card_refusals_for`),
/// None for one begun without a card. The list was once simply "the process's": whatever asked the index next and
/// was not answered -- the maker's grid, another card's open -- wrote into it, and the reader told the user this card
/// lacked mods it does not use (`oklib::absent_mods_scope_tests`, 2026-12-21).
static OWNER: Mutex<Option<u64>> = Mutex::new(None);
/// The ids of the open that has just run, in order. Emptied when the next card starts.
pub fn unanswered_guids() -> Vec<String> {
    UNANSWERED.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|s| s.iter().cloned().collect()).unwrap_or_default()
}
/// `unanswered_guids`, only if the open that began the list was of a card with one of these digests (the same card
/// parsed in either mode: the digest covers the parse mode as well as the bytes). Another card's list, or one no card
/// began: nothing. One open's list, never kept for a card once the next one starts.
pub fn unanswered_guids_of(digests: &[u64]) -> Vec<String> {
    let owner = *OWNER.lock().unwrap_or_else(|e| e.into_inner());
    if owner.is_some_and(|o| digests.contains(&o)) { unanswered_guids() } else { Vec::new() }
}

pub fn begin_card_refusals() -> u64 { begin_card_refusals_for(None) }
/// `begin_card_refusals` for the open of the card with this `source_digest`.
pub fn begin_card_refusals_for(card: Option<u64>) -> u64 {
    use std::sync::atomic::Ordering;
    UNANSWERED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).clear();
    *OWNER.lock().unwrap_or_else(|e| e.into_inner()) = card;
    let said = SAID.swap(0, Ordering::Relaxed);
    let suppressed = said.saturating_sub(REFUSE_CAP);
    if suppressed > 0 {
        crate::profile::line(format!("OKMODS unanswered: {suppressed} more of the previous card were not listed"));
    }
    suppressed
}

const REFUSE_CAP: u64 = 20;
static SAID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn refuse(what: &str, detail: &str) {
    use std::sync::atomic::Ordering;
    // A single id's question ("guid") names the id in `detail`; the bulk one ("guids") does not, and is not an id.
    // Only an open's own threads write the open's list: a thread of no open (the maker's grid, the reader's prewarm,
    // `oklib::library_reads_of_no_open`) is no card's, and its id is no card's missing mod.
    if what == "guid" && !crate::oklib::is_outside_opens() {
        UNANSWERED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).insert(detail.to_owned());
    }
    let n = SAID.fetch_add(1, Ordering::Relaxed);
    if n < REFUSE_CAP {
        crate::profile::line(format!("OKMODS unanswered {what}: {detail} (library index; the tree is never walked on an open)"));
    } else if n == REFUSE_CAP {
        crate::profile::line(format!("OKMODS unanswered: {REFUSE_CAP} listed for this card, the rest are counted only \
            (the count is said when the next card starts)"));
    }
}

#[test]
fn the_refusal_budget_is_per_card_and_says_how_many_it_swallowed() {
    // One card over the cap: the excess is counted and said when the next card starts, never dropped silently.
    begin_card_refusals();
    for i in 0..(REFUSE_CAP + 5) { refuse("guid", &format!("test-{i}")); }
    assert_eq!(begin_card_refusals(), 5, "the lines past the cap have to be counted");
    // The counter-case: the next card starts with the whole budget again, and a card under the cap says nothing.
    for i in 0..3 { refuse("guid", &format!("test-{i}")); }
    assert_eq!(begin_card_refusals(), 0, "a card under the cap must not report a suppressed count");
    assert_eq!(begin_card_refusals(), 0, "and twice in a row is still nothing");
}

/// What an id the GUID index cannot place actually is. Only `Missing` is a real gap -- a part the card asks for and
/// nothing provides. The other two used to be printed as gaps too, which drowned the real ones (the packaged
/// Release1124e run, 2026-11-24: five `SAC.*` plus two `kks.*` lines and one genuinely missing mod).
pub enum Unplaced {
    /// Some installed archive declares a migration for this id (`StripAll` of `kks.co_bra_00` by the KKS backport
    /// package): it is a legacy id the installation drops by design, not a mod to go looking for.
    Migrated { kind: String, by: String },
    /// An UncensorSelector body/genital id (`SAC.innie`, `SAC.clit`), which lives in that plugin's own manifests, not
    /// in a zipmod `<guid>`: the mods index is the wrong place to ask.
    UncensorPart,
    Missing,
}

/// Classify before reporting. `game_root` may be `mods/`'s parent; the uncensor question is answered from the
/// library's own `uncensor_v1` pack (25 archives, memoized), never by walking the tree.
pub fn classify(game_root: &Path, guid: &str) -> Unplaced {
    let key = guid.to_ascii_lowercase();
    // The index of the installation being used, not of the library in use: a Koikatsu 1 card opens from base_kk1,
    // whose index knows nothing of the player's Sunshine mods, so `kks.co_bra_00` -- a legacy id StripAll-ed by a
    // Sunshine mod, not a mod to go and find -- was classified Missing and shown on the reader's screen as a mod the
    // user should install (2026-12-17, the same root as the hair that came out as the default long hair).
    if let Some(db) = for_tree(&game_root.join("mods")).or_else(active) {
        if let Some((kind, by)) = db.migration(&key) { return Unplaced::Migrated { kind, by }; }
    }
    if uncensor_part_known(game_root, guid) { return Unplaced::UncensorPart; }
    Unplaced::Missing
}

/// The archives of this installation that declare a `StripAll` migration, for `mods::strip_all_guids` to read; `None`
/// when no index was built from it (then every manifest is read).
pub(crate) fn strip_all_archives(mods_dir: &Path) -> Option<Vec<PathBuf>> {
    let db = for_tree(mods_dir).filter(|_| built_from(mods_dir))?;
    let conn = db.conn.lock().unwrap_or_else(|e| e.into_inner());
    let mut st = conn.prepare_cached("SELECT DISTINCT a.id, a.path FROM migration m JOIN archive a ON a.id = m.archive \
        WHERE m.kind = 'StripAll' COLLATE NOCASE ORDER BY a.id").ok()?;
    let rows = st.query_map([], |r| r.get::<_, String>(1)).ok()?;
    rows.map(|rel| rel.ok().map(|rel| mods_dir.join(rel))).collect()
}

/// Whether an id is an UncensorSelector part, without listing an installation: the index's table of them, then the
/// library's own recorded packs. Asking the installation (`uncensor_guid_known(game_root, ..)`) listed its whole
/// `mods/` twice, before the open's view was up, on every card naming a mod that is not installed (2026-12-22).
fn uncensor_part_known(game_root: &Path, guid: &str) -> bool {
    if !crate::mods::uncensor_archives_for_guid(game_root, guid).is_empty() { return true; }
    let library = crate::oklib::active_dir();
    crate::mods::uncensor_guid_known(library.as_deref().unwrap_or(game_root), guid)
}

/// Report an id the GUID index could not place, as what it is. Returns whether it is a real gap.
pub fn report_unplaced(mods_dir: &Path, guid: &str) -> bool {
    let game_root = mods_dir.parent().unwrap_or(mods_dir);
    match classify(game_root, guid) {
        Unplaced::Migrated { kind, by } => {
            crate::profile::line(format!("OKMODS migrated guid: {guid} ({kind} by {by}; a legacy id, not a missing mod)"));
            false
        }
        Unplaced::UncensorPart => {
            crate::profile::line(format!("OKMODS uncensor part: {guid} (UncensorSelector id, not a zipmod GUID)"));
            false
        }
        Unplaced::Missing => { refuse("guid", guid); true }
    }
}


#[cfg(test)]
mod reindex_tests {
    use super::*;
    use std::io::Write;

    fn package(path: &Path, guid: &str) {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        zip.start_file("manifest.xml", zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
        write!(zip, "<manifest schema-ver='1'><guid>{guid}</guid><game>Koikatsu Sunshine</game></manifest>").unwrap();
        zip.finish().unwrap();
    }

    fn fixture(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("ok-reindex-{name}-{stamp}"));
        let (lib, mods) = (root.join("lib"), root.join("mods"));
        std::fs::create_dir_all(&lib).unwrap();
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(lib.join("oklib.json"), "{\"game\":\"kks\"}").unwrap();
        (root, lib, mods)
    }

    #[test]
    fn installed_snapshot_reads_all_physical_manifests_and_replaces_without_closing_old_reader() {
        let (root, lib, mods) = fixture("installed");
        let moved = root.join("另一个 安装").join("mods");
        std::fs::create_dir_all(&moved).unwrap();
        let nested = mods.join("中文 Mod");
        std::fs::create_dir(&nested).unwrap();
        let first = nested.join("one.ZIPMOD");
        let second = nested.join("two.zipmod");
        package(&first, "Existing.Mod");
        package(&second, "New.Mod");
        std::fs::write(mods.join("broken.zipmod"), b"not a zip").unwrap();
        let cache = lib.join("user-index");
        let _as_an_open = crate::oklib::hold_original_open();	// the view is the whole process's: no card opens under it
        crate::gamefs::set_narrow_mods(Some(crate::gamefs::NarrowMods::new(
            &root, std::slice::from_ref(&first), &[])));
        let result = prepare_installation_at(&mods, &cache, false);
        crate::gamefs::set_narrow_mods(None);
        let report = result.unwrap();
        assert_eq!((report.archives, report.guid_rows), (3, 2));
        assert!(!lib.join(DB_FILE).exists());
        let path = current_generation(&cache).unwrap();
        let old = Db::open(&path).unwrap();
        assert_eq!(guid_archive_with(&mods, &old, "nEw.MoD", None), Some(second.clone()));
        prepare_installation_at(&mods, &cache, false).unwrap();
        assert_eq!(current_generation(&cache).unwrap(), path);
        package(&second, "Changed.Mod");
        prepare_installation_at(&mods, &cache, true).unwrap();
        let latest = current_generation(&cache).unwrap();
        assert_ne!(latest, path);
        assert!(guid_archive_with(&mods, &old, "New.Mod", None).is_some());
        let latest = Db::open(&latest).unwrap();
        assert!(guid_archive_with(&mods, &latest, "New.Mod", None).is_none());
        assert_eq!(guid_archive_with(&mods, &latest, "Changed.Mod", None), Some(second.clone()));
        std::fs::copy(&second, moved.join("renamed.zipmod")).unwrap();
        prepare_installation_at(&moved, &lib.join("second-user-index"), false).unwrap();
        let different = installed_db(&moved).unwrap();
        assert_eq!(guid_archive_with(&moved, &different, "Changed.Mod", None), Some(moved.join("renamed.zipmod")));
        assert!(guid_archive_with(&moved, &different, "Existing.Mod", None).is_none());
        drop((old, latest, different));
        for dir in [&mods, &moved] {
            installed_indexes().write().unwrap().remove(&tree_key(dir));
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    /// **The index lists every archive of the tree by file name, nested ones included** -- what
    /// `gamefs::resolve_mod_archive` used to walk the whole `mods/` for on a reader's first card (0.4 s). Compared with
    /// the walk itself (`build(&mods).archives`), not with a list written down here. Reverse: make `archive_files_in`
    /// keep only top-level paths (`filter(|r| !r.contains('/'))`) -- the nested archive is missing and it goes red.
    #[test]
    fn the_index_lists_the_archives_the_walk_finds() {
        let (root, lib, mods) = fixture("files");
        std::fs::create_dir_all(mods.join("Pack/Sub")).unwrap();
        package(&mods.join("top.zipmod"), "test.top");
        package(&mods.join("Pack/Sub/Deep.ZIPMOD"), "test.deep");
        reindex(&lib, &mods).expect("built");
        let db = open(&lib).expect("opened");
        let listed = archive_files_in(&db, &mods);
        let mut names: Vec<&str> = listed.iter().map(|(n, _)| n.as_str()).collect();
        names.sort();
        assert_eq!(names, ["deep.zipmod", "top.zipmod"], "both, by lower-case file name");
        let deep = listed.iter().find(|(n, _)| n == "deep.zipmod").map(|(_, p)| p.clone()).unwrap();
        assert!(deep.is_file(), "and the path it gives is the real file: {}", deep.display());
        assert_eq!(listed.len(), build(&mods).archives.len(), "as many as the walk finds");
        drop(db);
        std::fs::remove_dir_all(&root).ok();
    }

    fn finds(lib: &Path, guid: &str) -> bool {
        open(lib).is_some_and(|db| !db.guid_rows(guid).is_empty())
    }

    /// A mod installed while the process is running is findable after a rebuild, and not before: the whole point of
    /// the knife. Arm 1 is in here rather than in an edit of the code, because it is reachable from outside: with no
    /// rebuild at all the new archive stays unknown, so it is not that it would have been found anyway.
    ///
    /// The plan's arm 2 -- rebuild the file but keep the handle, and watch the answer stay no -- is **not here, and
    /// not because it is weak: it cannot be built on this platform**. Writing is the very step Windows refuses while
    /// the handle is alive, so "wrote the new file without dropping the handle" is not a state that exists; the
    /// attempt ends in `os error 5` having written nothing. Tried on 2026-12-08, which is how that is known. What it
    /// was meant to protect -- that letting go of the handle is load-bearing -- is in
    /// `a_held_handle_makes_the_rebuild_fail_and_say_so` in a stronger form: with the handle held there is no
    /// rebuild at all, so no answer of it can be stale.
    #[test]
    fn reindex_finds_a_mod_installed_while_the_process_runs() {
        let (root, lib, mods) = fixture("finds");
        package(&mods.join("a.zipmod"), "test.a");
        let first = reindex(&lib, &mods).expect("the first rebuild");
        assert_eq!((first.archives, first.guid_rows), (1, 1), "one archive, one GUID");
        assert!(finds(&lib, "test.a"), "the archive the library was built with");
        assert!(!finds(&lib, "test.b"), "and nothing else");

        crate::appearance::catalog_watch::settle(&mods, || package(&mods.join("b.zipmod"), "test.b"));
        assert!(!finds(&lib, "test.b"), "arm 1: with no rebuild the new archive is still unknown");

        let second = reindex(&lib, &mods).expect("the rebuild");
        assert_eq!((second.archives, second.guid_rows), (2, 2));
        assert!(finds(&lib, "test.b"), "found, and only now");
        assert!(finds(&lib, "test.a"), "and the first one did not go away");
        std::fs::remove_dir_all(&root).ok();
    }

    /// Arm 3, and the reason `reindex` lets go of the handle before it writes rather than after: Windows refuses to
    /// replace a file this process has open, so a rebuild during a card open fails outright (`os error 5`). Measured
    /// 2026-12-08; the design depends on it, so it is asserted rather than remembered. Failing loudly is the right
    /// behaviour -- the wrong one would be reporting a rebuild that did not happen -- and the message has to say
    /// which of the two things went wrong, so that is checked too.
    #[test]
    fn a_held_handle_makes_the_rebuild_fail_and_say_so() {
        let (root, lib, mods) = fixture("held");
        package(&mods.join("a.zipmod"), "test.a");
        reindex(&lib, &mods).expect("the first rebuild");
        let held = open(&lib).expect("a handle of our own, as a card open in flight has");
        assert_eq!(held.guid_rows("test.a").len(), 1, "and it answers, so it is a live handle");
        package(&mods.join("b.zipmod"), "test.b");
        let failure = reindex(&lib, &mods).expect_err("the file cannot be replaced while that handle is alive");
        assert!(failure.contains("holding the database open"),
            "the message names the handle rather than only passing on the operating system's error: {failure}");
        drop(held);
        reindex(&lib, &mods).expect("and with the handle gone the same rebuild goes through");
        assert!(finds(&lib, "test.b"));
        std::fs::remove_dir_all(&root).ok();
    }

    /// `archive.id` IS the walk position and every query ranks candidates by it, so the rebuild has to lay the rows
    /// down in exactly the order `build` walked -- sorting them handed a bundle two archives ship to a different one
    /// and six original-card outfits came out different (2026-11-24). Read back with a denominator, and compared with
    /// `build`'s own list rather than with a list this test writes down, which would be a second copy of the order.
    ///
    /// Which assertion carries which half, because they are not the same thing. `stored == walked` guards the write:
    /// the rows go down in the order `build` handed over. It cannot guard `build` itself -- it reads the order from
    /// `build`, so a sort in there sorts both sides and the comparison still holds. That half is carried by the two
    /// assertions about `sorted`: a sort anywhere on the way makes the fixture's walk order equal its sorted order,
    /// and `walked != sorted` is what then fails. Checked both ways on 2026-12-08 (sorting `zips` in `build`: with
    /// four lower-case names nothing fired, with these four it does).
    #[test]
    fn the_rebuilt_rows_keep_the_walk_order() {
        let (root, lib, mods) = fixture("order");
        // Mixed case on purpose. The directory is enumerated case-insensitively, while sorting the list would be by
        // byte, which puts every capital first -- so these four names are a tree whose walk order and sorted order
        // are not the same, and the gate can tell them apart. Four lower-case names cannot: NTFS hands those back in
        // sorted order already, and a sort inside `build` is then a no-op the gate passes (tried, 2026-12-08).
        for name in ["m.zipmod", "a.zipmod", "Z.zipmod", "B.zipmod"] {
            package(&mods.join(name), &format!("test.{}", name.trim_end_matches(".zipmod")));
        }
        let walked: Vec<String> = build(&mods).archives;
        assert_eq!(walked.len(), 4, "four archives walked");
        let mut sorted = walked.clone();
        sorted.sort();
        assert_ne!(walked, sorted, "the fixture is a tree whose walk order is not its sorted order: {walked:?}");
        let report = reindex(&lib, &mods).expect("rebuilt");
        assert_eq!(report.archives, walked.len(), "as many rows as archives walked");
        let db = open(&lib).expect("opened");
        let conn = db.conn.lock().unwrap();
        let stored: Vec<String> = conn.prepare("SELECT path FROM archive ORDER BY id").unwrap()
            .query_map([], |r| r.get::<_, String>(0)).unwrap().filter_map(Result::ok).collect();
        drop(conn);
        assert_eq!(stored, walked, "row order is walk order, position for position");
        assert_ne!(stored, sorted, "and not the sorted order, which is what a sort anywhere on the way would give");
        drop(db);
        std::fs::remove_dir_all(&root).ok();
    }

    /// One walk order, in one place. The CLI's `mods-index` and the in-process rebuild answer the same question, and
    /// the way that could go wrong is quiet: a second body that walks the tree itself and drifts a line at a time,
    /// while both still look right. The compiler cannot see that, so it is scanned for, with comments stripped --
    /// this very paragraph names both functions, and a scan that reads its own explanation as the thing it forbids
    /// is as worthless red as it is green. Denominators first, so a scan that found nothing cannot pass.
    #[test]
    fn the_cli_route_and_the_in_process_route_share_one_body() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/oklib.rs");
        let text = std::fs::read_to_string(&path).expect("oklib.rs");
        let code: String = text.lines().map(|l| match l.find("//") { Some(i) => &l[..i], None => l })
            .collect::<Vec<_>>().join("\n");
        assert!(code.len() > 100_000, "the scan read the file: {} bytes of code", code.len());
        let body = code.split("fn write_mods_index").nth(1).expect("write_mods_index is still there");
        let body = &body[..body.find("\npub fn ").unwrap_or(body.len())];
        assert!(body.contains("modsindex::reindex"), "the CLI command goes through the shared body");
        for second in ["modsindex::build", "modsindex::write"] {
            assert!(!body.contains(second),
                "{second} is called here as well, so there are two walks again: {body}");
        }
    }
}

#[cfg(test)]
mod migration_resolution_tests {
    use super::*;

    /// A card keeps the GUID it was written with. When an installed mod has taken that id over, Sideloader's
    /// MigrateData decides what happens: `MigrateAll` hands the id to the archive that declares the migration,
    /// `StripAll` deletes it (and wins over any MigrateAll for the same id). `guid_archive` places the first kind and
    /// leaves the second unplaced; before 2026-11-27 it placed neither, so such a card silently lost those parts.
    #[test]
    fn migrate_all_places_a_legacy_id_while_strip_all_stays_unplaced() {
        let _no_open = crate::oklib::library_reads_of_no_open(); // reads of no open, so no original card's open (or a test standing in for one) narrows them: `oklib::library_reads_of_no_open`
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("ok-modsindex-migration-{stamp}"));
        let (lib, mods) = (root.join("lib"), root.join("mods"));
        std::fs::create_dir_all(&lib).unwrap();
        std::fs::create_dir_all(&mods).unwrap();
        let index = Index {
            archives: vec!["new.zipmod".to_string(), "other.zipmod".to_string()],
            migrations: vec![
                ("old.moved".to_string(), "MigrateAll".to_string(), "new.zipmod".to_string()),
                ("old.gone".to_string(), "StripAll".to_string(), "other.zipmod".to_string()),
                ("old.gone".to_string(), "MigrateAll".to_string(), "new.zipmod".to_string()),
            ],
            ..Default::default()
        };
        write(&lib, &mods, &index).expect("index written");
        let db = open(&lib).expect("index opened");
        assert_eq!(migrated_archive(&mods, &db, "Old.Moved", None), Some(mods.join("new.zipmod")),
            "a MigrateAll-ed id belongs to the archive that migrated it (and the id is matched case-insensitively)");
        assert_eq!(migrated_archive(&mods, &db, "old.gone", None), None,
            "StripAll wins over MigrateAll for the same id, as native MigrateData does");
        assert_eq!(migrated_archive(&mods, &db, "old.never-seen", None), None);
        let narrow: std::collections::HashSet<String> = ["other.zipmod".to_string()].into_iter().collect();
        assert_eq!(migrated_archive(&mods, &db, "old.moved", Some(&narrow)), None,
            "an archive this view does not serve cannot answer");
        drop(db);
        std::fs::remove_dir_all(&root).ok();
    }

    /// **Two ids that differ only in case are two different mods.** The original compares them case-sensitively
    /// (`UniversalAutoResolver`: `x.GUID == guid`), and this tree really has such a pair: `Elysia_hair` (limico,
    /// category 121, the hair the card wants) and `Elysia_Hair` (Solityl, category 122). The index lower-cased both,
    /// so the open took whichever came first and the card came out with no hair at all -- and nothing said so, since
    /// an id that resolves to *some* archive is not missing (2026-12-17).
    ///
    /// Reverse test: store the guids lower-cased again (`index.guids.entry(guid.to_ascii_lowercase())` in `read`),
    /// or drop the `exact` branch of `guid_archive`, and the two lookups below return the same archive.
    #[test]
    fn two_guids_that_differ_only_in_case_each_get_their_own_archive() {
        let _no_open = crate::oklib::library_reads_of_no_open(); // reads of no open, so no original card's open (or a test standing in for one) narrows them: `oklib::library_reads_of_no_open`
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("ok-modsindex-case-{stamp}"));
        let (lib, mods) = (root.join("lib"), root.join("mods"));
        std::fs::create_dir_all(&lib).unwrap();
        std::fs::create_dir_all(&mods).unwrap();
        let mut guids: std::collections::HashMap<String, Vec<(String, String)>> = Default::default();
        guids.insert("Elysia_hair".into(), vec![("limico.zipmod".into(), "1.0".into())]);
        guids.insert("Elysia_Hair".into(), vec![("solityl.zipmod".into(), "1.0".into())]);
        let index = Index {
            archives: vec!["limico.zipmod".to_string(), "solityl.zipmod".to_string()],
            guids,
            ..Default::default()
        };
        write(&lib, &mods, &index).expect("index written");
        let db = open(&lib).expect("index opened");
        assert_eq!(guid_archive_with(&mods, &db, "Elysia_hair", None), Some(mods.join("limico.zipmod")),
            "the card's own id must reach the archive that declares exactly that id");
        assert_eq!(guid_archive_with(&mods, &db, "Elysia_Hair", None), Some(mods.join("solityl.zipmod")),
            "and the other spelling is the other mod, not the same one");
        // An id nobody declares with that spelling still gets an answer, because a part from the wrong mod beats no
        // part at all -- it just says so in the log.
        assert!(guid_archive_with(&mods, &db, "ELYSIA_HAIR", None).is_some(),
            "with no exact match the other spellings stand in");
        // Both rows are still reachable without the case, so an older program reading this index sees what it saw.
        assert_eq!(db.guid_rows("elysia_hair").len(), 2, "the column still compares COLLATE NOCASE");
        drop(db);
        std::fs::remove_dir_all(&root).ok();
    }

    /// Two archives of one GUID: the one that is there is taken, whatever speaks for the other (C034, 2026-12-24). And a
    /// number is looked up for the mod that was named, not for whichever mod uses it.
    #[test]
    fn of_two_archives_the_one_that_is_there_answers() {
        let root = std::env::temp_dir().join(format!("ok-modsindex-there-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (lib, mods) = (root.join("lib"), root.join("mods"));
        std::fs::create_dir_all(&lib).unwrap();
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join("here.zipmod"), b"x").unwrap();
        let mut guids: std::collections::HashMap<String, Vec<(String, String)>> = Default::default();
        guids.insert("Kafka".into(), vec![("gone.zipmod".into(), "2.0".into()), ("here.zipmod".into(), "1.0".into())]);
        guids.insert("Gone".into(), vec![("gone.zipmod".into(), "2.0".into())]);
        let index = Index { archives: vec!["gone.zipmod".to_string(), "here.zipmod".to_string()], guids,
            list_slots: vec![("here.zipmod".into(), "Kafka".into(), 123, 14)], ..Default::default() };
        write(&lib, &mods, &index).expect("index written");
        let db = open(&lib).expect("index opened");
        assert_eq!(guid_archive_ranked(&mods, &db, "Kafka", None, false), Some(mods.join("gone.zipmod")), "as it was: the test tells them apart");
        assert_eq!(guid_archive_ranked(&mods, &db, "Kafka", None, true), Some(mods.join("here.zipmod")));
        assert_eq!(guid_archive_ranked(&mods, &db, "Gone", None, true), Some(mods.join("gone.zipmod")), "a single one is answered as ever");
        assert!(db.slot_archive(123, 14, "").is_some() && db.slot_archive(123, 14, "Kafka").is_some());
        assert!(db.slot_archive(123, 14, "Gone").is_none(), "another mod's number is not this mod's");
        drop(db);
        std::fs::remove_dir_all(&root).ok();
    }
}

#[cfg(test)]
mod load_order_tests {
    /// **The load order Sideloader resolves in is not ordinal.** Its `orderby x.Key` over the manifest GUID
    /// (`Sideloader.cs:648`) uses `Comparer<string>.Default`, which folds case; ordinal instead puts every upper-case
    /// GUID ahead of every lower-case one. `SAC.ucspack` against `com.deathweasel.x` is the discriminating pair:
    /// ordinal says `S`(0x53) < `c`(0x63), so SAC loads first, while the culture comparison compares `sac` with
    /// `com` and puts SAC **after**. Several archives really do declare the same category and id (this installation
    /// has such groups), and which one wins is which one the player sees, so the comparison is asked of the system
    /// (`CompareStringEx`, invariant locale) rather than approximated.
    ///
    /// This is not a claim of equality with the original: it runs on Unity's Mono, whose collation tables are its
    /// own. It is a claim that the case folding -- the part that actually moves winners -- is there.
    #[test]
    fn mod_load_order_folds_case_rather_than_comparing_bytes() {
        use std::cmp::Ordering;
        let ordinal = "SAC.ucspack".cmp("com.deathweasel.x");
        assert_eq!(ordinal, Ordering::Less, "the pair is only discriminating if ordinal puts SAC first");
        assert_eq!(super::guid_order("SAC.ucspack", "com.deathweasel.x"), Ordering::Greater,
            "`guid_order` compared bytes: with case folding `sac` comes after `com`, and an archive that should \
             have lost the slot wins it");
        // **And the system comparison itself, not just any case folding.** `a-b` against `a.b` separates the two:
        // byte order (even lower-cased first) puts `-`(0x2D) before `.`(0x2E), while the invariant collation weights
        // the hyphen as a dash and puts `a-b` **after**. Without this arm the test passed with `CompareStringEx`
        // switched off, because the fallback folds case too -- it guarded half of what its name claims (2026-12-17).
        #[cfg(windows)]
        assert_eq!(super::guid_order("a-b", "a.b"), Ordering::Greater,
            "the invariant collation is not being asked: `-` and `.` are being compared as bytes");
        // Equal strings stay equal, and the order is a total order both ways round.
        assert_eq!(super::guid_order("com.a", "com.a"), Ordering::Equal);
        assert_eq!(super::guid_order("com.a", "com.b"), Ordering::Less);
        assert_eq!(super::guid_order("com.b", "com.a"), Ordering::Greater);
    }
}
