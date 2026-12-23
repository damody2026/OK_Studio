//! OK base library: the shared character resources of the game and its mods
//! (bodies, heads, hair, clothes, accessories, textures, shaders), converted
//! to OK models so cards open without the game or any Unity data.
//!
//! Every query that turns Unity data into OK data goes through `memo`, keyed
//! by (source content id, query, arguments). Recording runs the query on the
//! real Unity source and appends the result to that source's OK model;
//! replaying answers it from the model. The extraction pipeline is unchanged:
//! `gamefs` hands it an in-memory model handle (`OKLIB001` + id) where it
//! would have read a Unity bundle.
//!
//! Layout of a library directory:
//!   oklib.json                 marker + version + `game` (which game's vanilla data: "kk" / "kks")
//!   models/<xx>/<id>.okmodel   one OK model per Unity source (see `Model`)
//!   sources.okidx              game observations: paths -> models, configs, lists (gamefs)
//!   missing.txt                replay queries that were not recorded (coverage gaps)
use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};

mod crowd_check;

pub const TOKEN_MAGIC: &[u8; 8] = b"OKLIB001";

/// `oklib.json`'s `version`: the library layout this build writes and reads. The compatibility gate
/// (`resources.rs`) blocks a library whose marker says something this build does not know, and a test there pins the
/// value so nobody can change the layout without deciding what it means for an installed resource pack.
pub const LIBRARY_VERSION: u32 = 2;
/// Which `oklib.json` versions this build can open. One entry until a version is deliberately kept compatible.
pub const LIBRARY_VERSIONS_KNOWN: &[u32] = &[2];
pub type Id = [u8; 16];
const MODEL_MAGIC: &[u8; 8] = b"OKMODEL2";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode { Record, Replay }

/// `.okmodel`: `OKMODEL2`, the 16-byte source id, then records appended in
/// conversion order: [u32 record length][u16 query length][query][u32 args
/// length][args (bincode)][u8 kind][payload].
///   kind 0: payload is the LZ4 value (bincode of the query result);
///   kind 1: payload is [u64 offset][u32 length] of an identical kind-0 value;
///   kind 2: payload is [u32 n] then n x [u64 offset][u32 length] of chunks.
/// Large values are split at content-defined boundaries; each distinct chunk
/// is stored once per model as a `#chunk` record (args = chunk hash), so the
/// same texture inside a mesh result and a texture result costs one copy.
#[derive(Default)]
struct Model {
    entries: HashMap<(String, Vec<u8>), Loc>,
    values: HashMap<u64, (u64, u32)>,
    chunks: HashMap<u64, (u64, u32)>,
    len: u64,
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
enum Loc { Packed(u64, u32), Chunks(Vec<(u64, u32)>) }

/// A model's record index, kept in the library's own work area so opening a model does not have to walk the whole
/// file: the walk reads a length prefix per record, and those are spread through the file, so a card that needs a few
/// records out of a 185 MiB model still touches a page per record across all of it (one card at outfit 0 walks ~1 GiB
/// over 64 models). What this holds is a restatement of the library's own files, **not a memo of a card open**: it
/// answers nothing a card open computed, so every card — including one never opened before — gets the same answer
/// from it, and the disk cache for card opens stays off. Same category as the decompressed index copy
/// `mapped_index` keeps in `work/index-cache`; `work/` is not version controlled and not in the manifest.
/// Keyed by the model file's length and write time, so a replaced model file is never answered from an old index.
/// Its proper home is the library build step; until then the first open that needs a model writes it.
/// Off switch: `OK_NO_MODEL_INDEX=1` (then every open walks the records, which is also the fallback when the index
/// cannot be read or written).
#[derive(serde::Serialize, serde::Deserialize)]
struct ModelIndex { entries: Vec<((String, Vec<u8>), Loc)>, chunks: Vec<(u64, (u64, u32))>, len: u64 }

fn model_index_path(path: &Path) -> Option<PathBuf> {
    if std::env::var_os("OK_NO_MODEL_INDEX").is_some() { return None; }
    let dir = active_dir()?.join("work").join("model-index");
    let meta = std::fs::metadata(path).ok()?;
    let stamp = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    Some(dir.join(format!("{}-{}-{stamp}.idx", path.file_stem()?.to_string_lossy(), meta.len())))
}
const CHUNK_QUERY: &str = "#chunk";
const CHUNK_MIN: usize = 4 * 1024;
const CHUNK_MAX: usize = 64 * 1024;
const CHUNK_MASK: u64 = (1 << 14) - 1;

fn gear() -> &'static [u64; 256] {
    static GEAR: std::sync::OnceLock<[u64; 256]> = std::sync::OnceLock::new();
    GEAR.get_or_init(|| {
        use sha2::Digest;
        std::array::from_fn(|i| u64::from_le_bytes(sha2::Sha256::digest([b'O', b'K', i as u8]).as_slice()[..8].try_into().unwrap()))
    })
}
/// Content-defined chunk boundaries (gear rolling hash).
pub(crate) fn chunk_spans(data: &[u8]) -> Vec<std::ops::Range<usize>> {
    let gear = gear();
    let mut spans = Vec::new();
    let mut start = 0;
    while start < data.len() {
        let end = (start + CHUNK_MAX).min(data.len());
        let mut cut = end;
        let mut h = 0u64;
        let mut i = start + CHUNK_MIN.min(end - start);
        while i < end {
            h = (h << 1).wrapping_add(gear[data[i] as usize]);
            if h & CHUNK_MASK == 0 { cut = i + 1; break; }
            i += 1;
        }
        spans.push(start..cut);
        start = cut;
    }
    spans
}

pub struct Store {
    pub dir: PathBuf,
    pub mode: Mode,
    models: Mutex<HashMap<Id, Arc<Mutex<Model>>>>,
    missing: Mutex<HashMap<String, u32>>,
    pub hits: AtomicU64,
    pub misses: AtomicU64,
    pub stored: AtomicU64,
    pub conflicts: AtomicU64,
    conflict_log: Mutex<HashMap<String, u32>>,
    /// Card-specific models next to the library: recorded while an original card becomes an OK card,
    /// replayed from the pack an OK card carries.
    pack: RwLock<Option<Arc<Store>>>,
    /// An OK card's pack held in memory for its open (`Store::in_memory`): (model, query, args) -> stored value.
    /// Nothing is written to disk; the table is freed with the open.
    /// Also a card pack being recorded (`Store::recording_in_memory`): nothing goes to disk.
    records: Option<RwLock<HashMap<(Id, String, Vec<u8>), crate::unity::SourceBytes>>>,
    /// The models `records` hold.
    record_models: RwLock<std::collections::HashSet<Id>>,
}

static ACTIVE: AtomicBool = AtomicBool::new(false);
/// The converter only needs ids/skeletons from stored results: packed values
/// are returned without restoring their texture references.
pub static CONVERTING: AtomicBool = AtomicBool::new(false);
static STORE: RwLock<Option<Arc<Store>>> = RwLock::new(None);

/// Whether `memo`/`memo_bytes` answer from (and record into) the library instead of running their computation.
pub(crate) fn memo_active() -> bool { ACTIVE.load(Ordering::Relaxed) }

pub fn active() -> Option<Arc<Store>> {
    if !ACTIVE.load(Ordering::Relaxed) { return None; }
    STORE.read().unwrap().clone()
}
pub fn mode() -> Option<Mode> { active().map(|s| s.mode) }
pub fn replaying() -> bool { mode() == Some(Mode::Replay) }

/// Whether an **original card** is being opened against an installation right now -- the narrow view's own open
/// (`with_zipmods`), as against a conversion (the whole mods tree) or an OK card (its own pack).
///
/// This cannot be `gamefs::narrow_mods_active()`, which is what it was first written as (2026-12-18): the
/// narrow view is not up yet while the questions that decide **what goes into it** are being asked, and the
/// resolve scope (`card::bare_texture_slots`) is one of those questions. Asked there, the view's own flag is
/// always false, and the card quietly opened with the game's default hair -- the very thing being fixed.
/// **Per open, not per process.** The reader opens a card in the foreground while it prewarms another in the
/// background and a conversion may run beside both; a process-wide flag would let one open's answer decide
/// another's parts. `with_zipmods_view` serialises *its own* callers (`ORIGINAL_OPEN`), but an OK card opens
/// without that lock, and an OK card that resolved a bare id would ask a question it has no recorded answer for
/// -- the failure this whole change is about. So the flag is the opening thread's, and a thread carrying an OK
/// card's pack (`pack_scope_here`) is never treated as an original open whatever it inherits.
thread_local! { static NARROW_OPEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
pub fn opening_original_card() -> bool { NARROW_OPEN.with(|n| n.get()) && !pack_scope_here() }
thread_local! {
    static CONVERTING_CARD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static IDS_UNRESOLVED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
/// This thread makes an OK card of a card: from the choice of its zipmods to its last open (`make_ok_card_for_outfit`).
/// `okstrict::converting()` is up only once the opens begin, too late for the choice of zipmods.
pub fn converting_card() -> bool { CONVERTING_CARD.with(|c| c.get()) }
/// This open leaves the ids without a GUID as the card stores them, as programs before 2026-12-23 do with an OK card.
pub fn ids_left_unresolved() -> bool { IDS_UNRESOLVED.with(|c| c.get()) }
#[cfg(test)]
pub(crate) fn while_converting(f: impl FnOnce()) { let _up = FlagUp::new(&CONVERTING_CARD); f() }
/// Sets one of the flags above until dropped.
struct FlagUp(&'static std::thread::LocalKey<std::cell::Cell<bool>>, bool);
impl FlagUp { fn new(flag: &'static std::thread::LocalKey<std::cell::Cell<bool>>) -> Self { FlagUp(flag, flag.with(|c| c.replace(true))) } }
impl Drop for FlagUp { fn drop(&mut self) { self.0.with(|c| c.set(self.1)); } }

struct NarrowOpenGuard(bool);
impl Drop for NarrowOpenGuard {
    fn drop(&mut self) { NARROW_OPEN.with(|n| n.set(self.0)); }
}

pub(crate) fn hex(id: &[u8]) -> String { id.iter().map(|b| format!("{b:02x}")).collect() }
pub fn id_hex(id: &Id) -> String { hex(id) }
pub(crate) fn id_hex_any(bytes: &[u8]) -> String { hex(bytes) }
pub fn id_from_hex_pub(s: &str) -> Option<Id> { id_from_hex(s) }
/// (query, args) of every record of a model.
pub fn model_records(dir: &Path, id: &Id) -> Result<Vec<(String, Vec<u8>)>, String> {
    let p = model_file(dir, id);
    if !p.is_file() { return Err(format!("{} not found", p.display())); }
    let mut v: Vec<_> = load_model(&p, false).entries.into_keys().collect();
    v.sort();
    Ok(v)
}
fn id_from_hex(s: &str) -> Option<Id> {
    if s.len() != 32 { return None; }
    let mut id = [0u8; 16];
    for (i, b) in id.iter_mut().enumerate() { *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?; }
    Some(id)
}

pub fn token_id(bytes: &[u8]) -> Option<Id> {
    if bytes.len() < 24 || &bytes[..8] != TOKEN_MAGIC { return None; }
    let mut id = [0u8; 16];
    id.copy_from_slice(&bytes[8..24]);
    Some(id)
}
/// In-memory model handle handed to the pipeline in place of Unity bytes.
pub fn token(id: &Id) -> Vec<u8> {
    let mut v = TOKEN_MAGIC.to_vec();
    v.extend_from_slice(id);
    v
}
/// Content id of Unity source bytes: length + CRC-32.
pub fn content_id(bytes: &[u8]) -> Id {
    if let Some(id) = token_id(bytes) { return id; }
    id_of(bytes.len() as u64, crc32fast::hash(bytes))
}
pub fn id_of(len: u64, crc: u32) -> Id {
    let mut id = [0u8; 16];
    id[..8].copy_from_slice(&len.to_le_bytes());
    id[8..12].copy_from_slice(&crc.to_le_bytes());
    id[12..].copy_from_slice(b"OKC1");
    id
}
pub fn is_unity_bundle(head: &[u8]) -> bool {
    [&b"UnityFS"[..], b"UnityWeb", b"UnityRaw", b"UnityArchive"].iter().any(|m| head.starts_with(m))
}
/// Identity of bundle bytes while a library is active (no hashing otherwise).
pub fn bundle_id(bytes: &[u8]) -> Option<Id> {
    if !ACTIVE.load(Ordering::Relaxed) { return token_id(bytes); }
    Some(content_id(bytes))
}

fn value_hash(bytes: &[u8]) -> u64 {
    use sha2::Digest;
    let digest = sha2::Sha256::digest(bytes);
    u64::from_le_bytes(digest[..8].try_into().unwrap())
}

#[cfg(windows)]
fn read_at(file: &File, buf: &mut [u8], offset: u64) -> std::io::Result<()> {
    use std::os::windows::fs::FileExt;
    let mut done = 0;
    while done < buf.len() {
        let n = file.seek_read(&mut buf[done..], offset + done as u64)?;
        if n == 0 { return Err(std::io::ErrorKind::UnexpectedEof.into()); }
        done += n;
    }
    Ok(())
}
#[cfg(not(windows))]
fn read_at(file: &File, buf: &mut [u8], offset: u64) -> std::io::Result<()> {
    use std::os::unix::fs::FileExt;
    file.read_exact_at(buf, offset)
}

pub fn model_path(dir: &Path, id: &Id) -> PathBuf {
    let h = hex(id);
    dir.join("models").join(&h[..2]).join(format!("{h}.okmodel"))
}

/// Local libraries of a library: where the models only third-party mods use (character and Studio mods) live, apart
/// from the shared library (the original game and the shared mods). `OK_LOCAL_LIBRARY` names them (`;`-separated, a
/// folder the user picks); without it `local_v1` beside the library is one when it exists. `--oklib split-local` moves
/// such models out of the library. Docs/BASE_LIBRARY_SHARED_RESOURCES_PLAN.md.
pub fn local_libraries(lib: &Path) -> Vec<PathBuf> {
    // Per library, for the life of the process: `model_file` asks for this on every model it does not find in the
    // library itself, and the answer costs an environment read and two directory stats (§十五).
    use std::sync::{Mutex, OnceLock};
    static MEMO: OnceLock<Mutex<Vec<(PathBuf, Vec<PathBuf>)>>> = OnceLock::new();
    let memo = MEMO.get_or_init(Default::default);
    if let Some((_, hit)) = memo.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(d, _)| d == lib) { return hit.clone(); }
    let out = local_libraries_uncached(lib);
    let mut memo = memo.lock().unwrap_or_else(|e| e.into_inner());
    if !memo.iter().any(|(d, _)| d == lib) { memo.push((lib.to_path_buf(), out.clone())); }
    out
}

fn local_libraries_uncached(lib: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::env::var("OK_LOCAL_LIBRARY").ok()
        .map(|v| v.split(';').map(str::trim).filter(|s| !s.is_empty()).map(PathBuf::from).collect()).unwrap_or_default();
    if out.is_empty() {
        if let Some(beside) = lib.parent().map(|p| p.join("local_v1")).filter(|d| d.join("models").is_dir()) { out.push(beside); }
    }
    out.retain(|d| d != lib);
    out
}

/// The file of model `id` of library `dir`: its own, else a local library's (`local_libraries`); the library's own
/// path when none has it (where a new model is recorded).
pub fn model_file(dir: &Path, id: &Id) -> PathBuf {
    let own = model_path(dir, id);
    if own.is_file() || !dir.join("oklib.json").is_file() { return own; }
    local_libraries(dir).iter().map(|l| model_path(l, id)).find(|p| p.is_file()).unwrap_or(own)
}

/// Which models this checkout holds, from one listing of `models/<ab>/` (and of each local library's), kept for the
/// life of the process. For the **whole-tree** questions only -- `gamefs::zip_lacks_models`, asked of every model
/// entry of every one of an installation's ~7300 recorded archives, where `model_file`'s two or three `is_file()`
/// calls each added up to ~0.35 s on the first card of a process (§十五 of Docs/CARD_OPEN_PERF_20261117.md). Those
/// answers are already frozen per archive by their own memo, so a listing is no staler than they were; everything
/// that asks about one card's own models keeps asking the file system (`model_file`, `has_model`).
pub fn models_present(dir: &Path) -> std::sync::Arc<std::collections::HashSet<Id>> {
    use std::sync::{Arc, Mutex, OnceLock};
    static PRESENT: OnceLock<Mutex<Vec<(PathBuf, Arc<std::collections::HashSet<Id>>)>>> = OnceLock::new();
    let memo = PRESENT.get_or_init(Default::default);
    if let Some((_, hit)) = memo.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(d, _)| d == dir) { return hit.clone(); }
    let mut set = std::collections::HashSet::new();
    let roots = std::iter::once(dir.to_path_buf()).chain(local_libraries(dir));
    for root in roots {
        for shard in std::fs::read_dir(root.join("models")).into_iter().flatten().flatten() {
            if !shard.file_type().map(|t| t.is_dir()).unwrap_or(false) { continue; }
            for model in std::fs::read_dir(shard.path()).into_iter().flatten().flatten() {
                let name = model.file_name().to_string_lossy().into_owned();
                let Some(stem) = name.strip_suffix(".okmodel") else { continue };
                if stem.len() != 32 { continue; }
                let mut id = [0u8; 16];
                if (0..16).all(|i| { u8::from_str_radix(&stem[i * 2..i * 2 + 2], 16).map(|b| id[i] = b).is_ok() }) { set.insert(id); }
            }
        }
    }
    let set = Arc::new(set);
    let mut memo = memo.lock().unwrap_or_else(|e| e.into_inner());
    if !memo.iter().any(|(d, _)| d == dir) { memo.push((dir.to_path_buf(), set.clone())); }
    set
}

/// Whether the active library (or the pack mounted over it) has model `id` in this checkout. A library records
/// sources whose models stay out of version control (third-party mods); those come from the real zipmods.
pub fn has_model(id: &Id) -> bool {
    let Some(store) = active() else { return false };
    model_file(&store.dir, id).is_file() || store.pack().is_some_and(|p| p.has_own_model(id))
}
/// Whether the **library** of this checkout has model `id`. A card's pack holding some records of a model is not the
/// model: a query those records do not answer cannot be computed either (the bundle itself is a third-party mod's,
/// out of version control), so a reach into such a model's internals is an absent model, not a recording-surface gap.
pub fn library_has_model(id: &Id) -> bool {
    active().is_some_and(|store| model_file(&store.dir, id).is_file())
}
/// Directory of the active library.
pub fn active_dir() -> Option<PathBuf> { active().map(|s| s.dir.clone()) }

/// A read-only model's index, scanned once per process while its file is unchanged (length and write time): the
/// store's model list starts empty for every card a conversion makes (it names the models the card used), and
/// scanning the same library files again was ~0.4 s of a card's CPU.
fn unchanged_model(path: &Path) -> Arc<Mutex<Model>> {
    type Kept = HashMap<PathBuf, (u64, Option<std::time::SystemTime>, Arc<Mutex<Model>>)>;
    static KEPT: std::sync::LazyLock<Mutex<Kept>> = std::sync::LazyLock::new(Default::default);
    let Ok(meta) = std::fs::metadata(path) else { return Arc::new(Mutex::new(load_model(path, false))) };
    let stamp = (meta.len(), meta.modified().ok());
    if let Some((len, modified, model)) = KEPT.lock().unwrap().get(path) {
        if (*len, *modified) == stamp { return model.clone(); }
    }
    let model = Arc::new(Mutex::new(load_model(path, false)));
    let mut kept = KEPT.lock().unwrap();
    if kept.len() >= 8192 { kept.clear(); }
    kept.insert(path.to_path_buf(), (stamp.0, stamp.1, model.clone()));
    model
}

/// The compatibility gate's selftest (`resources::resources_check(.., selftest)`): take one of the library's models
/// and ask it for its records. `sources.okidx` carries no version field to compare, so "does the library still answer"
/// is the only honest check -- a constant can match while the library answers nothing.
pub(crate) fn selftest_model(lib: &Path) -> Result<String, String> {
    let models = lib.join("models");
    let mut found: Option<PathBuf> = None;
    let subs = std::fs::read_dir(&models).map_err(|e| format!("{}: {e}", models.display()))?;
    'outer: for sub in subs.flatten() {
        let sub = sub.path();
        if !sub.is_dir() { continue; }
        for file in std::fs::read_dir(&sub).into_iter().flatten().flatten() {
            let path = file.path();
            if path.extension().is_some_and(|e| e == "okmodel") { found = Some(path); break 'outer; }
        }
    }
    let path = found.ok_or_else(|| format!("{}: no .okmodel", models.display()))?;
    let model = load_model(&path, false);
    if model.entries.is_empty() { return Err(format!("{}: no records", path.display())); }
    Ok(format!("{}: {} records", path.file_name().unwrap_or_default().to_string_lossy(), model.entries.len()))
}

/// Scan a model's record headers (values are not read).
fn load_model(path: &Path, hashes: bool) -> Model {
    let _section = crate::profile::spot("load_model scan");
    // The index beside the library answers the same thing the walk below builds (value hashes are not in it, so a
    // `hashes` scan always walks).
    let side = (!hashes).then(|| model_index_path(path)).flatten();
    if let Some(saved) = side.as_ref().and_then(|p| std::fs::read(p).ok())
        .and_then(|b| lz4_flex::block::decompress_size_prepended(&b).ok())
        .and_then(|b| bincode::deserialize::<ModelIndex>(&b).ok())
    {
        let _hit = crate::profile::spot("load_model index hit");
        return Model { entries: saved.entries.into_iter().collect(), values: HashMap::new(), chunks: saved.chunks.into_iter().collect(), len: saved.len };
    }
    let mut model = Model::default();
    // Mapped: the record index is read in place (a model file can be hundreds of MB).
    let Ok(file) = File::open(path) else { return model; };
    let Ok(bytes) = (unsafe { memmap2::Mmap::map(&file) }) else { return model; };
    if bytes.len() < 24 || &bytes[..8] != MODEL_MAGIC { return model; }
    let mut at = 24usize;
    let u32_at = |b: &[u8], at: usize| b.get(at..at + 4).map(|s| u32::from_le_bytes(s.try_into().unwrap()));
    let u64_at = |b: &[u8], at: usize| b.get(at..at + 8).map(|s| u64::from_le_bytes(s.try_into().unwrap()));
    // A torn final record (interrupted conversion) ends the scan.
    while let Some(total) = u32_at(&bytes, at).map(|n| n as usize) {
        let start = at + 4;
        let Some(record) = bytes.get(start..start + total) else { break; };
        let parse = || -> Option<(String, Vec<u8>, Loc)> {
            let ql = u16::from_le_bytes(record.get(0..2)?.try_into().ok()?) as usize;
            let query = std::str::from_utf8(record.get(2..2 + ql)?).ok()?.to_owned();
            let al = u32_at(record, 2 + ql)? as usize;
            let args = record.get(6 + ql..6 + ql + al)?.to_vec();
            let k = 6 + ql + al;
            let loc = match *record.get(k)? {
                0 => Loc::Packed((start + k + 1) as u64, (total - k - 1) as u32),
                1 => Loc::Packed(u64_at(record, k + 1)?, u32_at(record, k + 9)?),
                2 => {
                    let n = u32_at(record, k + 1)? as usize;
                    Loc::Chunks((0..n).map(|i| Some((u64_at(record, k + 5 + i * 12)?, u32_at(record, k + 13 + i * 12)?))).collect::<Option<Vec<_>>>()?)
                }
                _ => return None,
            };
            Some((query, args, loc))
        };
        let Some((query, args, loc)) = parse() else { break; };
        if query == CHUNK_QUERY {
            if let (Ok(hash), Loc::Packed(o, l)) = (<[u8; 8]>::try_from(args.as_slice()), &loc) { model.chunks.insert(u64::from_le_bytes(hash), (*o, *l)); }
        } else {
            if let (true, Loc::Packed(o, l)) = (hashes, &loc) { model.values.entry(value_hash_at(&bytes, *o, *l)).or_insert((*o, *l)); }
            model.entries.insert((query, args), loc);
        }
        at = start + total;
    }
    model.len = at as u64;
    if let Some(p) = side {
        let index = ModelIndex {
            entries: model.entries.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            chunks: model.chunks.iter().map(|(k, v)| (*k, *v)).collect(),
            len: model.len,
        };
        if let (Some(dir), Ok(bytes)) = (p.parent(), bincode::serialize(&index).map(|b| lz4_flex::block::compress_prepend_size(&b))) {
            let _ = std::fs::create_dir_all(dir);
            let tmp = p.with_extension(format!("{}.tmp", std::process::id()));
            if std::fs::write(&tmp, &bytes).is_ok() && std::fs::rename(&tmp, &p).is_err() { let _ = std::fs::remove_file(&tmp); }
            // Indexes of an earlier version of this model file (its length or write time changed) are dead.
            if let (Some(stem), Ok(read)) = (path.file_stem().map(|s| s.to_string_lossy().into_owned()), std::fs::read_dir(dir)) {
                for old in read.flatten().map(|e| e.path()).filter(|q| *q != p) {
                    let name = old.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    if name.starts_with(&format!("{stem}-")) && name.ends_with(".idx") { let _ = std::fs::remove_file(old); }
                }
            }
        }
    }
    if std::env::var_os("OK_PROFILE").is_some() {
        eprintln!(
            "ok-extract: PROFILE load_model scanned {:.1} MiB of {:.1} MiB, {} records: {}",
            at as f64 / 1048576.0, bytes.len() as f64 / 1048576.0, model.entries.len() + model.chunks.len(),
            path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
        );
    }
    model
}
/// Hash of a stored (compressed) value, for whole-value deduplication.
fn value_hash_at(bytes: &[u8], offset: u64, len: u32) -> u64 {
    bytes.get(offset as usize..(offset + len as u64) as usize)
        .and_then(|b| lz4_flex::block::decompress_size_prepended(b).ok()).map(|v| value_hash(&v)).unwrap_or(0)
}

fn read_loc(file: &File, loc: &Loc) -> Option<Vec<u8>> {
    let read = |offset: u64, len: u32| -> Option<Vec<u8>> {
        let mut buf = vec![0u8; len as usize];
        read_at(file, &mut buf, offset).ok()?;
        lz4_flex::block::decompress_size_prepended(&buf).ok()
    };
    match loc {
        Loc::Packed(offset, len) => read(*offset, *len),
        Loc::Chunks(parts) => {
            // Every part states its size: one buffer of the whole, each part decompressed into its place (grown part by
            // part, a large value was copied through every power of two below it).
            let mut blocks = Vec::with_capacity(parts.len());
            for (offset, len) in parts {
                let mut buf = vec![0u8; *len as usize];
                read_at(file, &mut buf, *offset).ok()?;
                let size = u32::from_le_bytes(buf.get(..4)?.try_into().ok()?) as usize;
                blocks.push((buf, size));
            }
            let mut out = vec![0u8; blocks.iter().map(|(_, size)| size).sum()];
            let mut at = 0;
            for (buf, size) in &blocks {
                if lz4_flex::block::decompress_into(&buf[4..], &mut out[at..at + size]).ok()? != *size { return None; }
                at += size;
            }
            Some(out)
        }
    }
}

/// `read_loc` for a result that may be large: its compressed parts are read through a map of the model file and
/// decompressed straight into a mapped temporary file.
fn read_loc_source(file: &File, loc: &Loc) -> Option<crate::unity::SourceBytes> {
    let map = unsafe { memmap2::Mmap::map(file) }.ok()?;
    let parts: Vec<(u64, u32)> = match loc { Loc::Packed(offset, len) => vec![(*offset, *len)], Loc::Chunks(parts) => parts.clone() };
    let blocks: Vec<&[u8]> = parts.iter().map(|(offset, len)| map.get(*offset as usize..*offset as usize + *len as usize)).collect::<Option<_>>()?;
    let sizes: Vec<usize> = blocks.iter().map(|b| b.get(..4).map(|s| u32::from_le_bytes(s.try_into().unwrap()) as usize)).collect::<Option<_>>()?;
    let total: usize = sizes.iter().sum();
    if (total as u64) < crate::unity::MAP_AT_LEAST { return read_loc(file, loc).map(crate::unity::SourceBytes::from); }
    crate::unity::SourceBytes::spill_with(total as u64, |out| {
        let mut at = 0;
        for (block, size) in blocks.iter().zip(&sizes) {
            if lz4_flex::block::decompress_into(&block[4..], &mut out[at..at + size]).ok()? != *size { return None; }
            at += size;
        }
        Some(())
    })
}

fn record_bytes(query: &str, args: &[u8], kind: u8, payload: &[u8]) -> Vec<u8> {
    let mut record = Vec::with_capacity(16 + query.len() + args.len() + payload.len());
    record.extend_from_slice(&(query.len() as u16).to_le_bytes());
    record.extend_from_slice(query.as_bytes());
    record.extend_from_slice(&(args.len() as u32).to_le_bytes());
    record.extend_from_slice(args);
    record.push(kind);
    record.extend_from_slice(payload);
    let mut out = (record.len() as u32).to_le_bytes().to_vec();
    out.extend_from_slice(&record);
    out
}

impl Store {
    pub fn open(dir: &Path, mode: Mode) -> Result<Store, String> {
        if mode == Mode::Record { std::fs::create_dir_all(dir).map_err(|e| e.to_string())?; }
        let marker = dir.join("oklib.json");
        if !marker.is_file() {
            if mode == Mode::Replay { return Err(format!("{} is not an OK base library", dir.display())); }
            std::fs::write(&marker, serde_json::to_vec_pretty(&serde_json::json!({"format":"oklib","version":LIBRARY_VERSION})).unwrap())
                .map_err(|e| e.to_string())?;
        }
        Ok(Store {
            dir: dir.to_owned(), mode, models: Mutex::new(HashMap::new()), missing: Mutex::new(HashMap::new()),
            hits: AtomicU64::new(0), misses: AtomicU64::new(0), stored: AtomicU64::new(0), conflicts: AtomicU64::new(0),
            conflict_log: Mutex::new(HashMap::new()), pack: RwLock::new(None), records: None, record_models: Default::default(),
        })
    }

    /// A replayed card pack in memory: its records answer queries directly (no model files).
    fn in_memory(records: impl IntoIterator<Item = ((Id, String, Vec<u8>), crate::unity::SourceBytes)>) -> Store {
        let records: HashMap<_, _> = records.into_iter().collect();
        Store {
            dir: PathBuf::new(), mode: Mode::Replay, models: Mutex::new(HashMap::new()), missing: Mutex::new(HashMap::new()),
            hits: AtomicU64::new(0), misses: AtomicU64::new(0), stored: AtomicU64::new(0), conflicts: AtomicU64::new(0),
            conflict_log: Mutex::new(HashMap::new()), pack: RwLock::new(None),
            record_models: RwLock::new(records.keys().map(|k| k.0).collect()),
            records: Some(RwLock::new(records)),
        }
    }

    /// A card pack being recorded in memory (begin_card_pack): the first value of a query is kept.
    fn recording_in_memory() -> Store {
        Store { mode: Mode::Record, ..Store::in_memory(std::iter::empty()) }
    }

    /// The records of an in-memory store, sorted.
    fn take_records(&self) -> Vec<PackRecord> {
        let mut out: Vec<PackRecord> = self.records.as_ref().map(|r| std::mem::take(&mut *r.write().unwrap()))
            .unwrap_or_default().into_iter().map(|((id, query, args), value)| PackRecord(id, query, args, value.to_vec())).collect();
        out.sort_by(|a, b| (a.0, &a.1, &a.2).cmp(&(b.0, &b.1, &b.2)));
        out
    }

    /// Whether this store holds model `id` (a model file, or records of it in memory).
    fn has_own_model(&self, id: &Id) -> bool {
        if self.records.is_some() { self.record_models.read().unwrap().contains(id) } else { model_file(&self.dir, id).is_file() }
    }

    fn model(&self, id: &Id) -> Arc<Mutex<Model>> {
        let mut models = self.models.lock().unwrap();
        models.entry(*id).or_insert_with(|| {
            let path = model_file(&self.dir, id);
            if self.mode == Mode::Record { Arc::new(Mutex::new(load_model(&path, true))) } else { unchanged_model(&path) }
        }).clone()
    }

    /// Records held by the models loaded in this session.
    pub fn len(&self) -> usize { self.models.lock().unwrap().values().map(|m| m.lock().unwrap().entries.len()).sum() }

    pub fn get_raw(&self, id: &Id, query: &str, args: &[u8]) -> Option<Vec<u8>> {
        self.get_raw_src(id, query, args).map(|(raw, _)| raw)
    }

    /// The stored result and whether it came from the card pack (which holds complete values: its
    /// sources are not library models, so packed texture references could not be restored).
    pub fn get_raw_src(&self, id: &Id, query: &str, args: &[u8]) -> Option<(Vec<u8>, bool)> {
        self.lookup(id, query, args, true)
    }

    /// `get_raw` for a query that may be absent from older records (`memo_bytes_optional`): its absence is not a gap
    /// of a strict open, since the caller falls back to the default value.
    pub fn get_raw_optional(&self, id: &Id, query: &str, args: &[u8]) -> Option<Vec<u8>> {
        self.lookup(id, query, args, false).map(|(raw, _)| raw)
    }

    fn lookup(&self, id: &Id, query: &str, args: &[u8], gap_if_missing: bool) -> Option<(Vec<u8>, bool)> {
        // An OK card's open reads a model only third-party mods use from its own pack (okstrict.rs): the library's
        // copy is a gap, copied into the card while it is sealed.
        // `|| !library_answer(query)`: the library may hold this model, and still not be the one to answer THIS query
        // for this card (okstrict::library_answer). Then the library's answer is discarded here exactly as a
        // non-shared model's is, and the caller recomputes.
        if self.mode == Mode::Replay && crate::okstrict::active().is_some()
            && (!crate::okstrict::library_model(id) || !crate::okstrict::library_answer(query)) {
            if let Some(raw) = self.pack().and_then(|p| p.get_own(id, query, args)) { note_pack_use(id, query, args); return Some((raw, true)); }
            let raw = self.get_own(id, query, args)?;
            if crate::okstrict::complete(|a| { a.records.insert((*id, query.to_owned(), args.to_vec()), raw.clone()); }) { return Some((raw, true)); }
            if gap_if_missing { crate::okstrict::gap(|| format!("model {} {query} {}", hex(id), describe_args(args))); }
            return None;
        }
        if let Some(raw) = self.get_own(id, query, args) {
            // The library answered. A card being RECORDED must still carry this answer whenever its own strict open
            // would not be allowed to come here for it: the model is one only third-party mods use (`shared-ignore`
            // excludes it from the shared resources), or the library may hold the model and still not be the one to
            // answer this query (`library_answer`). Without this the card opens only on a library that happens to
            // have the same model, and a card whose part comes from such a mod fails its strict open with
            // "the OK card has N unanswered question(s)" -- while the conversion itself reported no gap at all
            // (2026-11-27: two archives shipping `ztoki_04_socks_00.unity3d`, Docs/MOD_CATALOG_SUPPORT_20261126.md §4).
            if let Some(pack) = self.recording_pack() {
                if !crate::okstrict::library_model(id) || !crate::okstrict::library_answer(query) {
                    pack.put_raw(id, query, args, &raw);
                }
            }
            return Some((raw, false));
        }
        self.pack().and_then(|p| p.get_own(id, query, args)).map(|raw| { note_pack_use(id, query, args); (raw, true) })
    }

    /// `get_own` without holding a large result in memory (decompressed into a mapped temporary file).
    fn get_own_source(&self, id: &Id, query: &str, args: &[u8]) -> Option<crate::unity::SourceBytes> {
        // (a copy: a value kept past the open must not keep the whole pack alive)
        if let Some(records) = &self.records { return records.read().unwrap().get(&(*id, query.to_owned(), args.to_vec())).map(|v| crate::unity::SourceBytes::from(v.to_vec())); }
        let model = self.model(id);
        let loc = model.lock().unwrap().entries.get(&(query.to_owned(), args.to_vec()))?.clone();
        let file = File::open(model_file(&self.dir, id)).ok()?;
        read_loc_source(&file, &loc)
    }

    fn get_own(&self, id: &Id, query: &str, args: &[u8]) -> Option<Vec<u8>> {
        if let Some(records) = &self.records { return records.read().unwrap().get(&(*id, query.to_owned(), args.to_vec())).map(|v| v.to_vec()); }
        let model = self.model(id);
        let loc = model.lock().unwrap().entries.get(&(query.to_owned(), args.to_vec()))?.clone();
        let file = File::open(model_file(&self.dir, id)).ok()?;
        read_loc(&file, &loc)
    }

    /// The card pack: the one of the open running on this thread (PackScope), else the process-wide one.
    pub fn pack(&self) -> Option<Arc<Store>> {
        if self.mode == Mode::Replay { if let Some(scope) = pack_scope() { return scope.store.clone(); } }
        self.pack.read().unwrap().clone()
    }
    /// The pack being recorded (an original card becoming an OK card).
    // (recording is process-wide: an open's replayed pack is never one)
    fn recording_pack(&self) -> Option<Arc<Store>> { self.pack.read().unwrap().clone().filter(|p| p.mode == Mode::Record) }

    pub fn put_raw(&self, id: &Id, query: &str, args: &[u8], raw: &[u8]) {
        if self.mode != Mode::Record { return; }
        if let Some(records) = &self.records {
            records.write().unwrap().entry((*id, query.to_owned(), args.to_vec())).or_insert_with(|| raw.to_vec().into());
            self.record_models.write().unwrap().insert(*id);
            return;
        }
        let model = self.model(id);
        let mut m = model.lock().unwrap();
        let key = (query.to_owned(), args.to_vec());
        let path = model_file(&self.dir, id);
        if let Some(loc) = m.entries.get(&key).cloned() {
            let same = || File::open(&path).ok().and_then(|f| read_loc(&f, &loc)).is_some_and(|old| old == raw);
            // A refreshed query (OKLIB_REFRESH) appends the new value; the
            // later record of a key wins when the model is loaded.
            if refreshing(query) {
                if same() { return; }
                eprintln!("ok-extract: OKLIB_REFRESH replaced {query} {}", hex(id));
            } else {
                // Results keyed by skeleton topology must not depend on the card.
                if query.starts_with("skel:") && !same() {
                    self.conflicts.fetch_add(1, Ordering::Relaxed);
                    *self.conflict_log.lock().unwrap().entry(format!("{query} {}", hex(id))).or_default() += 1;
                }
                return;
            }
        }
        if m.len == 0 {
            if let Some(parent) = path.parent() { let _ = std::fs::create_dir_all(parent); }
            let mut header = MODEL_MAGIC.to_vec();
            header.extend_from_slice(id);
            if std::fs::write(&path, &header).is_err() { return; }
            m.len = header.len() as u64;
        }
        let mut out = Vec::new();
        let base = m.len;
        let loc;
        if raw.len() > CHUNK_MAX {
            let mut parts = Vec::new();
            let mut new_chunks = Vec::new();
            for span in chunk_spans(raw) {
                let piece = &raw[span];
                let h = value_hash(piece);
                if let Some(&loc) = m.chunks.get(&h).or_else(|| new_chunks.iter().find(|(k, _)| *k == h).map(|(_, l)| l)) { parts.push(loc); continue; }
                let packed = lz4_flex::block::compress_prepend_size(piece);
                let record = record_bytes(CHUNK_QUERY, &h.to_le_bytes(), 0, &packed);
                let at = (base + out.len() as u64 + record.len() as u64 - packed.len() as u64, packed.len() as u32);
                out.extend_from_slice(&record);
                new_chunks.push((h, at));
                parts.push(at);
            }
            let mut payload = (parts.len() as u32).to_le_bytes().to_vec();
            for (o, l) in &parts { payload.extend_from_slice(&o.to_le_bytes()); payload.extend_from_slice(&l.to_le_bytes()); }
            out.extend_from_slice(&record_bytes(query, args, 2, &payload));
            for (h, at) in new_chunks { m.chunks.insert(h, at); }
            loc = Loc::Chunks(parts);
        } else {
            let vh = value_hash(raw);
            match m.values.get(&vh).copied() {
                Some((o, l)) => {
                    let mut payload = o.to_le_bytes().to_vec();
                    payload.extend_from_slice(&l.to_le_bytes());
                    out.extend_from_slice(&record_bytes(query, args, 1, &payload));
                    loc = Loc::Packed(o, l);
                }
                None => {
                    let packed = lz4_flex::block::compress_prepend_size(raw);
                    let record = record_bytes(query, args, 0, &packed);
                    let at = (base + record.len() as u64 - packed.len() as u64, packed.len() as u32);
                    out.extend_from_slice(&record);
                    m.values.insert(vh, at);
                    loc = Loc::Packed(at.0, at.1);
                }
            }
        }
        let Ok(mut file) = std::fs::OpenOptions::new().append(true).open(&path) else { return; };
        if file.write_all(&out).is_err() { return; }
        m.len += out.len() as u64;
        m.entries.insert(key, loc);
        self.stored.fetch_add(1, Ordering::Relaxed);
    }

    pub fn flush(&self) {
        if self.records.is_some() { return; }
        let missing = self.missing.lock().unwrap();
        if !missing.is_empty() {
            let mut lines: Vec<_> = missing.iter().map(|(k, n)| format!("{n}\t{k}")).collect();
            lines.sort();
            let _ = std::fs::write(self.dir.join("missing.txt"), lines.join("\n") + "\n");
        }
        let conflicts = self.conflict_log.lock().unwrap();
        if !conflicts.is_empty() {
            let mut lines: Vec<_> = conflicts.iter().map(|(k, n)| format!("{n}\t{k}")).collect();
            lines.sort();
            let _ = std::fs::write(self.dir.join("conflicts.txt"), lines.join("\n") + "\n");
        }
    }

    pub fn note_missing(&self, what: String) {
        // (a card being sealed computes a query its own model lacks as every open did, and keeps the value: what that
        // computation could not read is no gap of the card, okstrict.rs)
        if !(what.starts_with("UNMEMOIZED ") && crate::okstrict::completing()) { crate::okstrict::gap(|| what.clone()); }
        self.misses.fetch_add(1, Ordering::Relaxed);
        *self.missing.lock().unwrap().entry(what).or_default() += 1;
    }
    pub fn clear_missing(&self) { self.missing.lock().unwrap().clear(); }
    pub fn missing_list(&self) -> Vec<(String, u32)> {
        let mut v: Vec<_> = self.missing.lock().unwrap().iter().map(|(k, n)| (k.clone(), *n)).collect();
        v.sort();
        v
    }
}

/// Every model of a library: (id, record count, bytes, queries by name).
pub fn model_summary(dir: &Path) -> Vec<(Id, usize, u64, BTreeMap<String, usize>)> {
    let mut out = Vec::new();
    let Ok(shards) = std::fs::read_dir(dir.join("models")) else { return out; };
    for shard in shards.flatten() {
        let Ok(files) = std::fs::read_dir(shard.path()) else { continue; };
        for file in files.flatten() {
            let path = file.path();
            let Some(id) = path.file_stem().and_then(|s| s.to_str()).and_then(id_from_hex) else { continue; };
            let model = load_model(&path, false);
            let mut queries = BTreeMap::new();
            let mut seen = std::collections::HashSet::new();
            let mut entries: Vec<_> = model.entries.iter().collect();
            entries.sort_by(|a, b| a.0.cmp(b.0));
            for ((query, _), loc) in entries {
                *queries.entry(query.clone()).or_default() += 1;
                // Stored bytes, each physical value/chunk counted once.
                let parts = match loc { Loc::Packed(o, l) => vec![(*o, *l)], Loc::Chunks(p) => p.clone() };
                for (o, l) in parts { if seen.insert(o) { *queries.entry(format!("~bytes {query}")).or_default() += l as usize; } }
            }
            *queries.entry("#chunks".to_owned()).or_default() += model.chunks.len();
            out.push((id, model.entries.len(), model.len, queries));
        }
    }
    out
}

/// Append every record of another library's models to `store`'s models.
/// Records already present are kept as they are.
pub fn merge_models(store: &Store, other: &Path) -> Result<usize, String> {
    let mut merged = 0;
    let Ok(shards) = std::fs::read_dir(other.join("models")) else { return Ok(0); };
    for shard in shards.flatten() {
        let Ok(files) = std::fs::read_dir(shard.path()) else { continue; };
        for file in files.flatten() {
            let path = file.path();
            let Some(id) = path.file_stem().and_then(|s| s.to_str()).and_then(id_from_hex) else { continue; };
            let model = load_model(&path, false);
            let handle = File::open(&path).map_err(|e| e.to_string())?;
            for ((query, args), loc) in &model.entries {
                let Some(raw) = read_loc(&handle, loc) else { continue; };
                let before = store.stored.load(Ordering::Relaxed);
                store.put_raw(&id, query, args, &raw);
                merged += (store.stored.load(Ordering::Relaxed) - before) as usize;
            }
        }
    }
    Ok(merged)
}

fn vendor_hook(label: &'static str) { note_unmemoized(label); }

/// Strict decode of every mesh-carrying record with the current types.
pub fn check_models(dir: &Path) -> Result<(usize, usize, Vec<String>), String> {
    let (mut models, mut checked, mut failures) = (0, 0, Vec::new());
    for shard in std::fs::read_dir(dir.join("models")).map_err(|e| e.to_string())?.flatten() {
        // models/ holds the shard folders **and** .gitignore, the non-shared list: reading that as a folder made
        // the whole pass fail on any library that has one, base_v1 included (found by e-painpoints, 2026-12-17).
        if !shard.path().is_dir() { continue; }
        for file in std::fs::read_dir(shard.path()).map_err(|e| e.to_string())?.flatten() {
            let path = file.path();
            let model = load_model(&path, false);
            let Ok(handle) = File::open(&path) else { continue };
            models += 1;
            for ((query, _), loc) in &model.entries {
                let Some(raw) = read_loc(&handle, loc) else { failures.push(format!("{} {query} unreadable", path.display())); continue };
                let ok = crate::unity::with_texture_plans(|| match query.as_str() {
                    "meshes_for_maindata" => Some(bincode::deserialize::<(Vec<crate::unity::ExtractedMesh>, Vec<(i64, Vec<String>)>)>(&raw).is_ok()),
                    "decode_all" => Some(bincode::deserialize::<(Vec<crate::unity::ExtractedMesh>, Vec<(String, Vec<u8>)>, Option<crate::pose::Skeleton>)>(&raw).is_ok()),
                    "base_bundle" => Some(bincode::deserialize::<(Vec<crate::unity::ExtractedMesh>, Option<crate::pose::Skeleton>, Vec<(String, Vec<u8>)>)>(&raw).is_ok()),
                    _ => None,
                });
                let Some(ok) = ok else { continue };
                checked += 1;
                if !ok { failures.push(format!("{} {query}", path.file_name().unwrap_or_default().to_string_lossy())); }
            }
        }
    }
    Ok((models, checked, failures))
}

/// Rewrite every model of a library through `fix(query, value)` (format
/// migrations); also drops unreachable bytes. Each model is written to a
/// temporary file first and replaces the original only when complete.
pub fn repack(dir: &Path, threads: usize, fix: impl Fn(&str, &[u8]) -> Option<Result<Vec<u8>, String>> + Sync) -> Result<(usize, usize, Vec<String>), String> {
    use rayon::prelude::*;
    let mut paths = Vec::new();
    for shard in std::fs::read_dir(dir.join("models")).map_err(|e| e.to_string())?.flatten() {
        // models/ holds the shard folders **and** .gitignore, the non-shared list: reading that as a folder made
        // the whole pass fail on any library that has one, base_v1 included (found by e-painpoints, 2026-12-17).
        if !shard.path().is_dir() { continue; }
        for file in std::fs::read_dir(shard.path()).map_err(|e| e.to_string())?.flatten() {
            if file.path().extension().is_some_and(|e| e == "okmodel") { paths.push(file.path()); }
        }
    }
    let temp = dir.join("work").join("repack");
    let _ = std::fs::remove_dir_all(&temp);
    let store = Store::open(&temp, Mode::Record)?;
    let failures = Mutex::new(Vec::new());
    let fixed = AtomicU64::new(0);
    let pool = rayon::ThreadPoolBuilder::new().num_threads(threads.max(1)).build().map_err(|e| e.to_string())?;
    pool.install(|| paths.par_iter().for_each(|path| {
        let Some(id) = path.file_stem().and_then(|s| s.to_str()).and_then(id_from_hex) else { return };
        let model = load_model(path, false);
        let Ok(handle) = File::open(path) else { return };
        let mut entries: Vec<_> = model.entries.iter().collect();
        entries.sort_by_key(|(_, loc)| match loc { Loc::Packed(o, _) => *o, Loc::Chunks(p) => p.first().map(|x| x.0).unwrap_or(0) });
        for ((query, args), loc) in entries {
            let Some(raw) = read_loc(&handle, loc) else { failures.lock().unwrap().push(format!("{} {query} unreadable", hex(&id))); continue };
            let raw = match fix(query, &raw) {
                None => raw,
                Some(Ok(v)) => { fixed.fetch_add(1, Ordering::Relaxed); v }
                Some(Err(e)) => { failures.lock().unwrap().push(format!("{} {query} {e}", hex(&id))); continue }
            };
            store.put_raw(&id, query, args, &raw);
        }
        store.forget_model(&id);
        let new = model_path(&temp, &id);
        if new.is_file() { let _ = std::fs::rename(&new, path); }
    }));
    let _ = std::fs::remove_dir_all(&temp);
    Ok((paths.len(), fixed.load(Ordering::Relaxed) as usize, failures.into_inner().unwrap()))
}

/// Conversion profile: inclusive seconds and calls per label (OKLIB_PROFILE=1).
static PROFILE: Mutex<BTreeMap<String, (f64, u64)>> = Mutex::new(BTreeMap::new());
pub fn profiling() -> bool { std::env::var_os("OKLIB_PROFILE").is_some() }
pub fn timed<R>(label: &str, f: impl FnOnce() -> R) -> R {
    if !profiling() { return f(); }
    let t = std::time::Instant::now();
    let r = f();
    let mut p = PROFILE.lock().unwrap();
    let e = p.entry(label.to_owned()).or_insert((0., 0));
    e.0 += t.elapsed().as_secs_f64(); e.1 += 1;
    r
}
pub fn print_profile() {
    let p = PROFILE.lock().unwrap();
    let mut v: Vec<_> = p.iter().collect();
    v.sort_by(|a, b| b.1.0.partial_cmp(&a.1.0).unwrap());
    for (k, (s, n)) in v.into_iter().take(30) { println!("OKPROFILE {s:9.2}s {n:7} {k}"); }
}

/// The `timed` rows of one card open, slowest first, and clears them for the next. On the open path these labels are
/// the inside of the mesh decode — the one segment an item's time is in (`Docs/CARD_OPEN_PERF_20261117.md` 第四节) —
/// so they are printed per open, to stderr beside the PROFILE rows, instead of once at the end of a conversion.
pub fn drain_profile() -> Vec<(String, f64, u64)> {
    let p = std::mem::take(&mut *PROFILE.lock().unwrap_or_else(|e| e.into_inner()));
    let mut v: Vec<_> = p.into_iter().map(|(k, (s, n))| (k, s, n)).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v
}

/// **Which base library the process reads, and who is reading it** (2026-12-22). The store (`STORE`) and the file
/// gateway (`gamefs::STATE`) are one for the whole process, and there are two libraries: a Koikatsu 1 card opens from
/// base_kk1, everything else from base_v1. A read that began with one and ended with the other came out wrong with no
/// error: a card open lost its face texture because a 1-on-1 item asked for base_v1 half way through. Binding the
/// library to the reading thread would miss the work an open spreads over the shared pool, so it is held instead:
/// whoever reads holds its library until it is done (`hold_library`), and a switch waits for the holders. Readers of
/// the library in use never wait for each other. `readers`: holds of all threads; `switching`: threads waiting to switch.
struct LibraryGate { readers: usize, switching: usize }
static GATE: Mutex<LibraryGate> = Mutex::new(LibraryGate { readers: 0, switching: 0 });
static GATE_MOVED: std::sync::Condvar = std::sync::Condvar::new();
thread_local! { static HOLDS_LIBRARY: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
fn holds_library() -> bool { HOLDS_LIBRARY.with(|h| h.get()) > 0 }

/// The library stays the process's until this is dropped, on the thread that took it.
#[must_use]
pub struct LibraryHold { back_to: Option<PathBuf>, _here: std::marker::PhantomData<*const ()> }
impl LibraryHold {
    fn taken(gate: &mut LibraryGate, back_to: Option<PathBuf>) -> Self {
        gate.readers += 1;
        HOLDS_LIBRARY.with(|h| h.set(h.get() + 1));
        LibraryHold { back_to, _here: std::marker::PhantomData }
    }
}
impl Drop for LibraryHold {
    fn drop(&mut self) {
        // Putting the outer library back is a switch like any other: whoever joined this one finishes first.
        let mut gate = match &self.back_to {
            Some(lib) => {
                let (gate, in_use) = wait_for_library(Some(lib));
                if !in_use { let _ = switch_library(lib); }
                gate
            }
            None => GATE.lock().unwrap_or_else(|e| e.into_inner()),
        };
        gate.readers -= 1;
        HOLDS_LIBRARY.with(|h| h.set(h.get() - 1));
        drop(gate);
        GATE_MOVED.notify_all();
    }
}

fn library_in_use(game: &Path) -> bool {
    active().is_some_and(|s| s.mode == Mode::Replay && crate::gamefs::normalize(&s.dir) == crate::gamefs::normalize(game))
        && crate::gamefs::serves_from_library(game)
}
/// Under `GATE`. Two steps (the store, then the file gateway): without the lock a second thread saw the store active
/// while gamefs was not yet, and read the library directory as a game installation ("game_root missing abdata").
fn switch_library(game: &Path) -> Result<(), String> {
    let t = std::time::Instant::now();
    activate(game, Mode::Replay)?;
    let store_ms = t.elapsed().as_secs_f64() * 1e3;
    crate::gamefs::activate(crate::gamefs::Mode::Replay, game, game)?;
    if crate::profile_enabled() { crate::profile::line(format!("ok-extract: PROFILE library switch to {}: store {store_ms:.1}ms, file gateway {:.1}ms",
        game.display(), t.elapsed().as_secs_f64() * 1e3 - store_ms)); }
    Ok(())
}
/// Waits until this thread may use `want` (None: no library at all), and says whether it is in use already.
fn wait_for_library(want: Option<&Path>) -> (std::sync::MutexGuard<'static, LibraryGate>, bool) {
    let mine = HOLDS_LIBRARY.with(|h| h.get());
    // A pool thread keeps working while it waits: the reader it waits for may have work queued on this very pool.
    let pool = rayon::current_thread_index().is_some();
    let began = std::time::Instant::now();
    let (mut waiting, mut said) = (false, false);
    let mut gate = GATE.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        let in_use = want.map_or(active().is_none(), library_in_use);
        // Readers of the library in use join at once -- except that a newcomer lets a waiting switch have its turn
        // first (a Studio scene opens items without a gap). Only for so long: the newcomer may be a thread the
        // present reader is waiting for.
        let turn = in_use && gate.switching > usize::from(waiting) && mine == 0 && !pool && began.elapsed() < std::time::Duration::from_millis(300);
        if (in_use && !turn) || (!in_use && gate.readers <= mine) {
            if waiting { gate.switching -= 1; }
            return (gate, in_use);
        }
        if !in_use && !waiting { gate.switching += 1; waiting = true; }
        if !said && began.elapsed() > std::time::Duration::from_secs(10) {
            said = true;
            crate::profile::line(format!("ok-extract: waiting to read {} for 10 s: {} read(s) of {} are not finished",
                want.map_or_else(|| "no library".into(), |w| w.display().to_string()), gate.readers - mine,
                active_dir().unwrap_or_default().display()));
        }
        if pool {
            drop(gate);
            if rayon::yield_now() != Some(rayon::Yield::Executed) { std::thread::sleep(std::time::Duration::from_millis(1)); }
            gate = GATE.lock().unwrap_or_else(|e| e.into_inner());
        } else {
            gate = GATE_MOVED.wait_timeout(gate, std::time::Duration::from_millis(50)).unwrap_or_else(|e| e.into_inner()).0;
        }
    }
}

/// `game` is the base library this thread reads until the returned hold is dropped; None: `game` is not a base library.
/// Take it for the whole of one read, before the first question and until the last. A hold inside a hold is free; one
/// for the other library puts the outer one's back when it ends. An original card's lock comes first when both are
/// taken (`lock_original_open`), never the other way round.
pub fn hold_library(game: &Path) -> Result<Option<LibraryHold>, String> {
    if !game.join("oklib.json").is_file() { return Ok(None); }
    let (mut gate, in_use) = wait_for_library(Some(game));
    let back_to = (!in_use && holds_library()).then(active_dir).flatten();
    if !in_use {
        if let Err(e) = switch_library(game) {
            if let Some(lib) = &back_to { let _ = switch_library(lib); }
            drop(gate);
            GATE_MOVED.notify_all();
            return Err(e);
        }
    }
    let hold = LibraryHold::taken(&mut gate, back_to);
    drop(gate);
    if !in_use { GATE_MOVED.notify_all(); }
    Ok(Some(hold))
}

/// A game root that is an OK base library opens cards from the library alone
/// (no installation, no Unity data). Activated once per library directory.
/// It is the process's library when this returns, and only that: a read that has to finish with it takes `hold_library`.
pub fn ensure_library(game: &Path) -> Result<bool, String> {
    if !game.join("oklib.json").is_file() { return Ok(false); }
    let (gate, in_use) = wait_for_library(Some(game));
    let switched = if in_use { Ok(()) } else { switch_library(game) };
    drop(gate);
    if !in_use { GATE_MOVED.notify_all(); }
    switched.map(|()| true)
}
impl Store {
    /// Models opened since the last `forget_models` (what a card uses).
    pub fn touched(&self) -> Vec<Id> { let mut v: Vec<Id> = self.models.lock().unwrap().keys().copied().collect(); v.sort(); v }
    pub fn forget_models(&self) { self.models.lock().unwrap().clear(); }
    /// Drop one model's in-memory index (conversion: the source is done).
    pub fn forget_model(&self, id: &Id) { self.models.lock().unwrap().remove(id); }
}

pub const CARD_CHUNK: &[u8; 4] = b"okLb";
/// An OK card's own resources (card-specific zipmod data converted to OK form).
pub const PACK_CHUNK: &[u8; 4] = b"okLc";
/// The card's identity carried over when it is made again (`remake_ok_card`): 64 hex digits, the identity the card
/// had before (Tools/prepare_street_social_selection.lua `card_identity`, `apng-<id>`). Names, profiles and the save
/// know a heroine by it; without it a card remade with a new pack (same character, new bytes) became a stranger.
pub const IDENTITY_CHUNK: &[u8; 4] = b"okId";
/// A card whose pack was trimmed to what its opens read (`pack-trim`): JSON with the base library it was trimmed
/// against. **A trimmed pack is a card with an implicit dependency on that library.** The records it dropped were
/// the ones the shared library answered here; another machine's library (another version, or shared resources made
/// again) may answer differently and ask for a record this trim did not keep -- and the card would look as
/// self-sufficient as ever until it fails to open there. So the stamp is kept, and a failed open says it
/// (`trim_note`). Docs/OK_BREEDING.md.
pub const TRIM_CHUNK: &[u8; 4] = b"okTm";

/// A card's identity: its `okId` chunk when it has one, else the sha256 of its bytes without the `okVo` chunk (its
/// own TTS voice) and the mods' `okMx`/`okMr` (okmods.rs `IDENTITY_EXCLUDED`), as `card_identity` in
/// Tools/prepare_street_social_selection.lua and `OKCardIdentity` (Source/OpenKoikatsu/OKCardIdentity.h) compute it.
pub fn card_identity(bytes: &[u8]) -> Option<String> { ok_card_mods::card_identity(bytes) }

/// The card with its `okId` chunk set to `id` (placed right before IEND, replacing one it had).
pub fn with_card_identity(bytes: &[u8], id: &str) -> Result<Vec<u8>, String> { ok_card_mods::with_card_identity(bytes, id) }

/// An OK card made again keeps the identity it had; an original KKS card made into an OK card for the first time
/// has none to keep (its identity is that of the OK card made).
fn keep_identity(input: &[u8], made: Vec<u8>) -> Result<Vec<u8>, String> {
    // HairDeck hair the card keeps (okHk) is hers, not made from zipmods: it stays.
    let made = match crate::portable::hairdeck::card_payload(input) { Some(p) => crate::cardbake::with_chunk(&made, crate::portable::hairdeck::CHUNK, p)?, None => made };
    // What mods stored in the card (okMx/okMr) is kept exactly as it was.
    let made = crate::okmods::carry_over(input, made)?;
    if png_chunk(input, CARD_CHUNK).is_none() && png_chunk(input, IDENTITY_CHUNK).is_none() { return Ok(made); }
    match card_identity(input) { Some(id) => with_card_identity(&made, &id), None => Ok(made) }
}

/// `OK_PACK_USED=<file>`: every pack record an open answers from, appended as it is served, one line
/// `<id> <query> <args>` in the same spelling as `--oklib pack-keys`'s `record` lines (fields 2-4), so the two
/// `sort -u` against each other. Duplicates are not filtered here -- the open asks for the same record many times and
/// filtering would need a set as large as the pack.
///
/// What it is for: a bred child exported as a whole card carries the union of her ancestors' packs
/// (`refresh_edited_ok_card` keeps a pack that already covers every outfit as it is, rather than recording a fresh
/// one), so the card grows with every generation -- measured on one lineage, 2026-11-28: whole card 93.5 MB (gen 1),
/// 105.0, 124.9, 137.6 (gen 4), pack 41.4 -> 90.0 MB, records 776 -> 1514. These lines are how to tell "one more
/// ancestor's resources, all of them hers to wear" from "resources nobody in this lineage wears any more", which is
/// what decides whether there is anything to trim. Diagnostic only, off unless the variable is set.
fn note_pack_use(id: &Id, query: &str, args: &[u8]) {
    if let Some(used) = PACK_USED.read().unwrap().as_ref() {
        used.lock().unwrap_or_else(|e| e.into_inner()).insert((*id, query.to_owned(), args.to_vec()));
    }
    static OUT: std::sync::OnceLock<Option<Mutex<std::io::BufWriter<File>>>> = std::sync::OnceLock::new();
    let Some(out) = OUT.get_or_init(|| std::env::var_os("OK_PACK_USED")
        .and_then(|path| File::options().create(true).append(true).open(path).ok())
        .map(|f| Mutex::new(std::io::BufWriter::new(f)))) else { return };
    let mut out = out.lock().unwrap_or_else(|e| e.into_inner());
    let _ = writeln!(out, "{} {query} {}", hex(id), hex(args));
    let _ = out.flush();
}

/// Collecting the pack records an open is served, for `trim_card_pack`. Set while a trim's opens run.
type PackKey = (Id, String, Vec<u8>);
static PACK_USED: RwLock<Option<Mutex<std::collections::HashSet<PackKey>>>> = RwLock::new(None);

/// `okLc` payload: zstd of this. Records are kept uncompressed inside (models compress per record with
/// LZ4; one zstd stream over all of them is several times smaller) and rebuilt into model files on mount.
#[derive(serde::Serialize, serde::Deserialize)]
struct CardPack { version: u32, index: crate::gamefs::Index, records: Vec<PackRecord> }
/// (model, query, args, value). The byte fields go through serde as byte strings: the same bincode bytes as a Vec<u8>
/// (length, then the bytes), read in one copy instead of byte by byte (a 170 MB pack: ~1.05 s -> ~0.1 s).
#[derive(serde::Serialize, serde::Deserialize)]
struct PackRecord(Id, String, #[serde(with = "pack_bytes")] Vec<u8>, #[serde(with = "pack_bytes")] Vec<u8>);
mod pack_bytes {
    pub fn serialize<S: serde::Serializer>(v: &[u8], s: S) -> Result<S::Ok, S::Error> { s.serialize_bytes(v) }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = Vec<u8>;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("bytes") }
            fn visit_byte_buf<E: serde::de::Error>(self, v: Vec<u8>) -> Result<Vec<u8>, E> { Ok(v) }
            fn visit_bytes<E: serde::de::Error>(self, v: &[u8]) -> Result<Vec<u8>, E> { Ok(v.to_vec()) }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Vec<u8>, A::Error> {
                let mut out = Vec::with_capacity(seq.size_hint().unwrap_or(0));
                while let Some(b) = seq.next_element()? { out.push(b); }
                Ok(out)
            }
        }
        d.deserialize_byte_buf(V)
    }
}
/// `CardPack` read in place: the values stay in the decoded pack bytes (an open used to copy them all out, a second
/// copy of a pack of hundreds of MB).
#[derive(serde::Deserialize)]
struct CardPackRef<'a> { version: u32, #[serde(borrow)] index: crate::gamefs::IndexRef<'a>, #[serde(borrow)] records: Vec<PackRecordRef<'a>> }
#[derive(serde::Deserialize)]
struct PackRecordRef<'a>(Id, String, #[serde(with = "pack_bytes")] Vec<u8>, &'a [u8]);
pub(crate) const CARD_PACK_VERSION: u32 = 2;

/// Start recording what an original card needs beyond the library (call with the library active and the
/// zipmod fallback set): gamefs observations into the overlay, Unity query results into `dir`.
/// True while an original card is being turned into an OK card (its okLc pack records what the card reads).
pub fn recording_card_pack() -> bool { active().is_some_and(|s| s.recording_pack().is_some()) }

pub fn begin_card_pack(dir: &Path) -> Result<(), String> {
    let store = active().filter(|s| s.mode == Mode::Replay).ok_or("library not active")?;
    let _ = std::fs::remove_dir_all(dir);
    // Parsed bundles answer repeated queries from their own caches: start cold so every query is recorded.
    crate::unity::clear_bundle_cache();
    *store.pack.write().unwrap() = Some(Arc::new(Store::recording_in_memory()));
    crate::gamefs::set_overlay(Some(Default::default()), true);
    Ok(())
}

/// Stop recording; the `okLc` payload (None when the library covered everything).
pub fn end_card_pack() -> Result<Option<Vec<u8>>, String> {
    match take_card_pack()? { Some(pack) => encode_card_pack(&pack).map(Some), None => Ok(None) }
}

/// `end_card_pack` before it is encoded (None when the library covered everything).
fn take_card_pack() -> Result<Option<CardPack>, String> {
    let index = crate::gamefs::take_overlay().unwrap_or_default();
    let Some(pack) = active().and_then(|s| s.pack.write().unwrap().take()) else { return Ok(None) };
    if pack.records.is_some() {
        let records = pack.take_records();
        if records.is_empty() && index.files.is_empty() && index.dirs.is_empty() && index.zips.is_empty() { return Ok(None); }
        return Ok(Some(CardPack { version: CARD_PACK_VERSION, index, records }));
    }
    pack.flush();
    let mut models = Vec::new();
    let mut records = Vec::new();
    if let Ok(shards) = std::fs::read_dir(pack.dir.join("models")) {
        for file in shards.flatten().flat_map(|d| std::fs::read_dir(d.path()).into_iter().flatten().flatten()) {
            let Some(id) = file.path().file_stem().and_then(|s| s.to_str()).and_then(id_from_hex) else { continue };
            let model = load_model(&file.path(), false);
            let handle = File::open(file.path()).map_err(|e| e.to_string())?;
            for ((query, args), loc) in &model.entries {
                let raw = read_loc(&handle, loc).ok_or_else(|| format!("card pack: unreadable {query}"))?;
                records.push((id, query.clone(), args.clone(), raw));
            }
            models.push((id, std::fs::metadata(file.path()).map(|m| m.len() as usize).unwrap_or(0)));
        }
    }
    models.sort_by(|a, b| a.0.cmp(&b.0));
    records.sort_by(|a, b| (a.0, &a.1, &a.2).cmp(&(b.0, &b.1, &b.2)));
    if std::env::var_os("OKLIB_PACK_SIZES").is_some() {
        for (id, records, bytes, queries) in model_summary(&pack.dir) {
            let mut by: Vec<_> = queries.iter().filter(|(k, _)| k.starts_with("~bytes ")).collect();
            by.sort_by(|a, b| b.1.cmp(a.1));
            eprintln!("ok-extract: card pack model {} records={records} bytes={bytes} {:?}", hex(&id), by.iter().take(8).collect::<Vec<_>>());
        }
    }
    let _ = std::fs::remove_dir_all(&pack.dir);
    let summary = format!("models={} model bytes={} records={} files={} dirs={} zips={} zip entries={}", models.len(),
        models.iter().map(|m| m.1).sum::<usize>(), records.len(), index.files.len(), index.dirs.len(), index.zips.len(),
        index.zips.values().map(|z| z.entries.len()).sum::<usize>());
    if records.is_empty() && index.files.is_empty() && index.dirs.is_empty() && index.zips.is_empty() { return Ok(None); }
    eprintln!("ok-extract: card pack {summary}");
    Ok(Some(CardPack { version: CARD_PACK_VERSION, index, records: records.into_iter().map(|(a, b, c, d)| PackRecord(a, b, c, d)).collect() }))
}

/// The `okLc` payload of a pack: zstd (OK_PACK_LEVEL, default 3) on all hardware threads. Level 9 made cards ~5%
/// smaller for several times the CPU, an eighth of a batch conversion's; reading is as fast either way.
/// Written in independent frames of this many bytes (each states its size), compressed and decoded in parallel.
const PACK_FRAME: usize = 16 << 20;

fn encode_card_pack(pack: &CardPack) -> Result<Vec<u8>, String> {
    use rayon::prelude::*;
    // (sized first: grown by doubling, a 400 MB pack was copied through every power of two below it)
    let mut raw = Vec::with_capacity(bincode::serialized_size(pack).map_err(|e| e.to_string())? as usize);
    bincode::serialize_into(&mut raw, pack).map_err(|e| e.to_string())?;
    let level = std::env::var("OK_PACK_LEVEL").ok().and_then(|v| v.parse().ok()).unwrap_or(3);
    let frames = raw.par_chunks(PACK_FRAME).map(|part| zstd::bulk::compress(part, level)).collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(frames.concat())
}

/// An `okLc` payload decompressed. Concatenated frames are one zstd stream to any reader; when every frame states
/// its size (packs written since 2026-10-29) they are decoded in parallel into their places: one frame of a 400 MB
/// pack took ~0.2 s of the card's open.
pub(crate) fn decode_card_pack_bytes(chunk: &[u8]) -> Result<Vec<u8>, String> {
    use rayon::prelude::*;
    use zstd::zstd_safe;
    let whole = || zstd::stream::decode_all(chunk).map_err(|e| format!("card pack: {e}"));
    let (mut frames, mut pos) = (Vec::new(), 0);
    while pos < chunk.len() {
        let len = zstd_safe::find_frame_compressed_size(&chunk[pos..]).ok().filter(|&l| l > 0);
        let size = zstd_safe::get_frame_content_size(&chunk[pos..]).ok().flatten();
        let (Some(len), Some(size)) = (len, size) else { return whole() };
        frames.push((pos, len, size as usize));
        pos += len;
    }
    if frames.len() < 2 { return whole(); }
    let mut out = vec![0u8; frames.iter().map(|f| f.2).sum()];
    let mut places = Vec::with_capacity(frames.len());
    let mut rest = &mut out[..];
    for &(_, _, size) in &frames { let (place, tail) = rest.split_at_mut(size); places.push(place); rest = tail; }
    frames.par_iter().zip(places.into_par_iter()).try_for_each(|(&(at, len, size), place)| {
        match zstd::bulk::decompress_to_buffer(&chunk[at..at + len], place) {
            Ok(n) if n == size => Ok(()),
            Ok(n) => Err(format!("card pack: frame of {n} bytes, {size} stated")),
            Err(e) => Err(format!("card pack: {e}")),
        }
    })?;
    Ok(out)
}

/// What a sealing or converting open copied from the library, added to a pack (its own entries keep precedence).
fn merge_additions(pack: &mut CardPack, adds: crate::okstrict::Additions) {
    for (key, entry) in adds.index.files { pack.index.files.entry(key).or_insert(entry); }
    for (key, dir) in adds.index.dirs { pack.index.dirs.entry(key).or_insert(dir); }
    for (key, zip) in adds.index.zips {
        let own = pack.index.zips.entry(key).or_insert_with(|| crate::gamefs::ZipIndex { names: zip.names.clone(), entries: Default::default() });
        for (i, entry) in zip.entries { own.entries.entry(i).or_insert(entry); }
    }
    let have: std::collections::HashSet<(Id, String, Vec<u8>)> = pack.records.iter().map(|r| (r.0, r.1.clone(), r.2.clone())).collect();
    pack.records.extend(adds.records.into_iter().filter(|(k, _)| !have.contains(k)).map(|((id, query, args), value)| PackRecord(id, query, args, value)));
    pack.records.sort_by(|a, b| (a.0, &a.1, &a.2).cmp(&(b.0, &b.1, &b.2)));
}

/// The card with pack `other` (an `okLc` payload, e.g. an outfit's from another OK card) merged into its own: its own
/// files, zips and records keep precedence, the other's are added (a pack made when it has none).
pub fn merge_card_pack(card: &[u8], other: &[u8]) -> Result<Vec<u8>, String> {
    let decode = |chunk: &[u8]| -> Result<CardPack, String> {
        let pack: CardPack = bincode::deserialize(&decode_card_pack_bytes(chunk)?).map_err(|e| format!("card pack: {e}"))?;
        if pack.version != CARD_PACK_VERSION { return Err(format!("card pack version {} (expected {CARD_PACK_VERSION})", pack.version)); }
        Ok(pack)
    };
    let mut pack = match png_chunk(card, PACK_CHUNK) { Some(chunk) => decode(chunk)?, None => CardPack { version: CARD_PACK_VERSION, index: Default::default(), records: Vec::new() } };
    let add = decode(other)?;
    for (key, entry) in add.index.files { pack.index.files.entry(key).or_insert(entry); }
    for (key, dir) in add.index.dirs { pack.index.dirs.entry(key).or_insert(dir); }
    for (key, zip) in add.index.zips {
        let own = pack.index.zips.entry(key).or_insert_with(|| crate::gamefs::ZipIndex { names: zip.names.clone(), entries: Default::default() });
        for (i, entry) in zip.entries { own.entries.entry(i).or_insert(entry); }
    }
    let have: std::collections::HashSet<(Id, String, Vec<u8>)> = pack.records.iter().map(|r| (r.0, r.1.clone(), r.2.clone())).collect();
    pack.records.extend(add.records.into_iter().filter(|r| !have.contains(&(r.0, r.1.clone(), r.2.clone()))));
    pack.records.sort_by(|a, b| (a.0, &a.1, &a.2).cmp(&(b.0, &b.1, &b.2)));
    crate::tree_answers::with_chunk(card, PACK_CHUNK, &encode_card_pack(&pack)?)
}

fn decode_pack(chunk: &[u8]) -> Result<CardPack, String> {
    let pack: CardPack = bincode::deserialize(&decode_card_pack_bytes(chunk)?).map_err(|e| format!("card pack: {e}"))?;
    if pack.version != CARD_PACK_VERSION { return Err(format!("card pack version {} (expected {CARD_PACK_VERSION})", pack.version)); }
    Ok(pack)
}

/// `okLc` payloads merged into one, in precedence order (the first that has an entry keeps it), encoded once; None
/// when there are none. A bred child that depends on her parents (breed.rs) opens with her own pack and theirs.
pub fn merge_pack_payloads(payloads: &[&[u8]]) -> Result<Option<Vec<u8>>, String> {
    use rayon::prelude::*;
    if payloads.is_empty() { return Ok(None); }
    let packs = payloads.par_iter().map(|p| decode_pack(p)).collect::<Result<Vec<_>, _>>()?;
    let mut out = CardPack { version: CARD_PACK_VERSION, index: Default::default(), records: Vec::new() };
    let mut have = std::collections::HashSet::new();
    for add in packs {
        for (key, entry) in add.index.files { out.index.files.entry(key).or_insert(entry); }
        for (key, dir) in add.index.dirs { out.index.dirs.entry(key).or_insert(dir); }
        for (key, zip) in add.index.zips {
            let own = out.index.zips.entry(key).or_insert_with(|| crate::gamefs::ZipIndex { names: zip.names.clone(), entries: Default::default() });
            for (i, entry) in zip.entries { own.entries.entry(i).or_insert(entry); }
        }
        for r in add.records { if have.insert((r.0, r.1.clone(), r.2.clone())) { out.records.push(r); } }
    }
    out.records.sort_by(|a, b| (a.0, &a.1, &a.2).cmp(&(b.0, &b.1, &b.2)));
    encode_card_pack(&out).map(Some)
}

/// What the pack `full` (an `okLc` payload) holds beyond `parents` merged in precedence order: the entries they lack or
/// hold otherwise. None: nothing (the parents' packs give the whole of it).
pub fn pack_delta(full: &[u8], parents: &[&[u8]]) -> Result<Option<Vec<u8>>, String> {
    let full = decode_pack(full)?;
    let base = match merge_pack_payloads(parents)? { Some(merged) => decode_pack(&merged)?, None => CardPack { version: CARD_PACK_VERSION, index: Default::default(), records: Vec::new() } };
    let same = |a: &crate::gamefs::Entry, b: Option<&crate::gamefs::Entry>| b.is_some_and(|b| bincode::serialize(a).ok() == bincode::serialize(b).ok());
    let mut out = CardPack { version: CARD_PACK_VERSION, index: Default::default(), records: Vec::new() };
    for (key, entry) in full.index.files { if !same(&entry, base.index.files.get(&key)) { out.index.files.insert(key, entry); } }
    for (key, dir) in full.index.dirs { if base.index.dirs.get(&key) != Some(&dir) { out.index.dirs.insert(key, dir); } }
    for (key, zip) in full.index.zips {
        let theirs = base.index.zips.get(&key);
        let entries: BTreeMap<usize, crate::gamefs::Entry> = zip.entries.into_iter().filter(|(i, e)| !same(e, theirs.and_then(|z| z.entries.get(i)))).collect();
        if theirs.is_none() || !entries.is_empty() { out.index.zips.insert(key, crate::gamefs::ZipIndex { names: zip.names, entries }); }
    }
    let theirs: HashMap<(Id, &str, &[u8]), &[u8]> = base.records.iter().map(|r| ((r.0, r.1.as_str(), r.2.as_slice()), r.3.as_slice())).collect();
    out.records = full.records.into_iter().filter(|r| theirs.get(&(r.0, r.1.as_str(), r.2.as_slice())) != Some(&r.3.as_slice())).collect();
    if out.records.is_empty() && out.index.files.is_empty() && out.index.dirs.is_empty() && out.index.zips.is_empty() { return Ok(None); }
    encode_card_pack(&out).map(Some)
}

/// The `ok-extract` program the sealing steps run in (one process per step): this one when it is ok-extract, else
/// OK_EXTRACT_EXE, else a release build found from the base library or from the running program (inside Unreal the
/// current program is the editor or the game).
///
/// A package reaches its library through a junction: `<package>/Content/IndependentResources` is mounted inside the
/// staged project, and that project has no `Tools` of its own, so taking the staged path literally is what made a
/// packaged Studio report the program as missing while it sat in the package root. The link is therefore resolved
/// before the search, and the program's own folders are searched too, for a layout that ships the tool beside it.
pub(crate) fn ok_extract_exe(lib: &Path) -> Result<PathBuf, String> {
    let current = std::env::current_exe().map_err(|e| e.to_string())?;
    if current.file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.starts_with("ok-extract")) { return Ok(current); }
    if let Some(exe) = std::env::var_os("OK_EXTRACT_EXE").map(PathBuf::from).filter(|p| p.is_file()) { return Ok(exe); }
    // Beside the program first, then the project layout, from the nearest ancestor outwards.
    const RELS: [&str; 3] = ["ok-extract.exe", "Tools/ok-extract/ok-extract.exe", "Tools/ok-extract/target/release/ok-extract.exe"];
    let resolved = std::fs::canonicalize(lib).unwrap_or_else(|_| lib.to_path_buf());
    let mut roots: Vec<PathBuf> = Vec::new();
    for base in [lib, resolved.as_path(), current.as_path()] {
        for anc in base.ancestors().take(8) { if !roots.iter().any(|r| r == anc) { roots.push(anc.to_path_buf()); } }
    }
    for root in &roots {
        for rel in RELS { let exe = root.join(rel); if exe.is_file() { return Ok(exe); } }
    }
    Err(format!("ok-extract.exe not found (looked for {} under the base library {} and beside the program {}); \
        set OK_EXTRACT_EXE", RELS.join(", "), resolved.display(), current.display()))
}

/// A PNG chunk's data.
pub fn png_chunk<'a>(bytes: &'a [u8], kind: &[u8; 4]) -> Option<&'a [u8]> {
    if bytes.len() < 8 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" { return None; }
    let mut pos = 8usize;
    while pos + 12 <= bytes.len() {
        let len = u32::from_be_bytes(bytes[pos..pos + 4].try_into().ok()?) as usize;
        if &bytes[pos + 4..pos + 8] == kind { return bytes.get(pos + 8..pos + 8 + len); }
        if &bytes[pos + 4..pos + 8] == b"IEND" { return None; }
        pos += 12 + len;
    }
    None
}

/// Mounts an OK card's pack over the active library (overlay index, pack models extracted once to a
/// cache keyed by the pack's hash). Unmounted when the guard drops. None: the card carries no pack.
pub fn mount_card_pack(card: &Path) -> Result<Option<PackMount>, String> {
    let bytes = crate::card::card_file_bytes(card).map_err(|e| e.to_string())?;
    // An OK card opens from its own data and the shared resources only (okstrict.rs), a card without a pack too; an
    // original card being made into one (its pack recorded) reads its zipmods.
    let strict = (png_chunk(&bytes, CARD_CHUNK).is_some() && !recording_card_pack()).then(crate::okstrict::for_open);
    let tree = crate::tree_answers::parse(&bytes);
    let tree_identity = png_chunk(&bytes, crate::tree_answers::CHUNK).map(|c| hex(&hash16(c))).unwrap_or_default();
    if strict.is_some() && tree.is_none() && !crate::tree_answers::recording() {
        return Err(format!("{}: the OK card has no okLt answers (made before 2026-10-28; ok-extract X:/NoGame --oklib seal \
            <base library> <card> completes it)", card.display()));
    }
    let Some(chunk) = png_chunk(&bytes, PACK_CHUNK) else {
        if strict.is_none() { return Ok(None) }
        active().filter(|s| s.mode == Mode::Replay).ok_or("library not active")?;
        return Ok(Some(mount_scope(PackScope { overlay: crate::gamefs::replay_overlay_of(Default::default()), store: None,
            identity: String::new(), mods_identity: String::new(), fallback_used: AtomicBool::new(false), pool: std::sync::OnceLock::new(), tree, tree_identity, strict })));
    };
    // Each open has its own pack (PackScope), held in memory for that open only: many pack-carrying cards open at
    // once, and nothing is written to disk.
    active().filter(|s| s.mode == Mode::Replay).ok_or("library not active")?;
    let (profile, t) = (std::env::var_os("OK_PROFILE").is_some(), std::time::Instant::now());
    // (the pack's identity hashed while it is decompressed)
    let (raw, identity) = rayon::join(|| decode_card_pack_bytes(chunk), || hex(&hash16(chunk)));
    let raw = crate::unity::SourceBytes::from(raw?);
    if profile { crate::profile::line(format!("ok-extract: PROFILE pack zstd {} -> {} bytes {:>8.1}ms", chunk.len(), raw.len(), t.elapsed().as_secs_f64() * 1e3)); }
    let pack: CardPackRef = bincode::deserialize(&raw).map_err(|e| format!("card pack: {e}"))?;
    if pack.version != CARD_PACK_VERSION { return Err(format!("card pack version {} (expected {CARD_PACK_VERSION})", pack.version)); }
    if profile { crate::profile::line(format!("ok-extract: PROFILE pack decoded {:>8.1}ms ({} records)", t.elapsed().as_secs_f64() * 1e3, pack.records.len())); }
    let CardPackRef { index, records, .. } = pack;
    let index = crate::gamefs::pack_index(index, &raw);
    remember_settings(pack_mark(&bytes), crate::gamefs::settings_of(&index));
    LAST_PACK_MODELS.store(records.iter().map(|r| r.0).collect::<std::collections::BTreeSet<_>>().len() as u64, Ordering::Relaxed);
    let base = raw.as_ptr() as usize;
    let records = records.into_iter().map(|PackRecordRef(id, query, args, value)| ((id, query, args), raw.sub(value.as_ptr() as usize - base, value.len())));
    let pack_store = Arc::new(Store::in_memory(records));
    if profile { crate::profile::line(format!("ok-extract: PROFILE pack store in memory {:>8.1}ms", t.elapsed().as_secs_f64() * 1e3)); }
    // What the pack serves under mods/ (zipmods, their entries, listings): the mods-tree memos only depend on this.
    let mods_view = {
        let in_mods = |k: &String| k.to_ascii_lowercase().replace('\\', "/").contains("mods/");
        let files: Vec<_> = index.files.iter().filter(|(k, _)| in_mods(k)).collect();
        let dirs: Vec<_> = index.dirs.iter().filter(|(k, _)| in_mods(k)).collect();
        // Nothing under mods/: the library's own tree, the same memos as without a pack (and as a prewarm).
        if files.is_empty() && dirs.is_empty() && index.zips.is_empty() { String::new() }
        else { hash16_serialized(&(files, dirs, &index.zips)).map(|id| hex(&id)).unwrap_or_else(|| identity.clone()) }
    };
    Ok(Some(mount_scope(PackScope { overlay: crate::gamefs::replay_overlay_of(index), store: Some(pack_store), identity,
        mods_identity: mods_view, fallback_used: AtomicBool::new(false), pool: std::sync::OnceLock::new(), tree, tree_identity, strict })))
}

fn mount_scope(scope: PackScope) -> PackMount {
    let scope = Arc::new(scope);
    ACTIVE_SCOPES.lock().unwrap_or_else(|e| e.into_inner()).push(Arc::downgrade(&scope));
    let previous = PACK_SCOPE.with(|c| c.replace(Some(scope.clone())));
    PackMount { scope, previous }
}

/// A replayed OK card's pack (okLc) for one open: its overlay index, models and identities. Set on the thread that
/// opens the card and on the threads of its own pool (pack_parallel), so cards opening at once each read their own
/// pack (it used to be process-wide: one pack-carrying card opened at a time, a hundred girls one after another).
pub struct PackScope {
    pub overlay: Arc<crate::gamefs::Overlay>,
    /// The pack's models (none: an OK card without a pack).
    store: Option<Arc<Store>>,
    identity: String,
    mods_identity: String,
    /// The open read installed zipmods (gamefs::fallback_used, per open).
    pub fallback_used: AtomicBool,
    /// What the card answers of its open's mods-tree questions (`okLt`, tree_answers.rs).
    pub tree: Option<Arc<crate::tree_answers::Table>>,
    /// The identity of those answers (the `okLt` chunk hashed; "" when the card has none). **Two different cards can
    /// mount the same pack**: two children of the same parents carry no pack of their own and open from their
    /// parents', so their pack identity is equal. What a view memoises is built from these answers, not from the
    /// pack, so keyed on the pack alone the second sibling opened in one process reused the first one's catalogue,
    /// and then asked a question that only its own card answers (`okLt cat 412 9992`, 2026-11-28).
    tree_identity: String,
    /// An OK card's open: its own data and the shared resources only (okstrict.rs).
    pub strict: Option<Arc<crate::okstrict::Strict>>,
    pool: std::sync::OnceLock<Option<rayon::ThreadPool>>,
}
thread_local! { static PACK_SCOPE: std::cell::RefCell<Option<Arc<PackScope>>> = const { std::cell::RefCell::new(None) }; }
// A thread of an open's pool: weak, so the pool (held by the scope) ends with the open.
thread_local! { static POOL_SCOPE: std::cell::RefCell<std::sync::Weak<PackScope>> = const { std::cell::RefCell::new(std::sync::Weak::new()) }; }
/// This thread works for an open with its own pack (not the fallback to the only one open).
pub fn pack_scope_here() -> bool { own_scope().is_some() }
/// The open's pack on this thread, to hand to a job it starts elsewhere (enter_pack_scope there).
pub fn current_pack_scope() -> Option<Arc<PackScope>> { own_scope() }
/// Works for that open's pack until the guard drops (a spawned job of the open).
pub fn enter_pack_scope(scope: Option<Arc<PackScope>>) -> PackScopeGuard {
    let previous = scope.map(|s| PACK_SCOPE.with(|c| c.replace(Some(s))));
    PackScopeGuard(previous)
}
pub struct PackScopeGuard(Option<Option<Arc<PackScope>>>);
impl Drop for PackScopeGuard {
    fn drop(&mut self) { if let Some(previous) = self.0.take() { PACK_SCOPE.with(|c| *c.borrow_mut() = previous); } }
}
fn own_scope() -> Option<Arc<PackScope>> { PACK_SCOPE.with(|c| c.borrow().clone()).or_else(|| POOL_SCOPE.with(|c| c.borrow().upgrade())) }
/// This thread opens an OK card from her own data (not one being sealed or converted, which reads the zipmods).
pub(crate) fn opens_from_its_own() -> bool {
    #[cfg(test)]
    { static SHARED: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); if *SHARED.get_or_init(|| std::env::var_os("OK_TEST_SHARED_VIEW").is_some()) { return false; } }
    own_scope().is_some_and(|s| s.strict.as_ref().is_some_and(|s| s.only_reads()))
}
// A thread that works for no open (the reader's startup prewarm, `prewarm`): never handed the only open's pack, which
// made its scans of the whole tree that card's reads (an OK card's strict open counted them as its gaps).
thread_local! { static OUTSIDE_OPENS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
pub fn mark_outside_opens() { OUTSIDE_OPENS.with(|o| o.set(true)); }
pub fn is_outside_opens() -> bool { OUTSIDE_OPENS.with(|o| o.get()) }
/// `mark_outside_opens` for as long as the returned guard lives, then put back as it was: for work that belongs to no
/// open but runs on a thread that may later do one (the game thread working out an OK card's clothes rules from the
/// library, `clothing_rules::load_uncached`). Without it, an original card opening at the same time on another thread
/// lent this one its process-wide zipmod fallback and narrow view (`gamefs::fallback_roots`, `narrow_mods`): the
/// library's GUID questions went to *that* installation's index, every mod of the OK card came back unanswered, and
/// its rules came out wrong (`portable_rules_are_native_and_remain_available_offline`, red only beside other tests,
/// 2026-12-21).
#[must_use]
pub fn outside_opens_scope() -> OutsideOpens { OutsideOpens(OUTSIDE_OPENS.with(|o| o.replace(true))) }
pub struct OutsideOpens(bool);
impl Drop for OutsideOpens { fn drop(&mut self) { OUTSIDE_OPENS.with(|o| o.set(self.0)); } }
/// Holds the lock every original card's open holds (`with_zipmods_view`), for a test that has to set the
/// process-wide fallback itself without an open running beside it.
#[cfg(test)]
pub(crate) fn hold_original_open() -> impl Drop { lock_original_open() }

thread_local! { static HOLDS_ORIGINAL_OPEN: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }
/// `ORIGINAL_OPEN`, taken so that this thread knows it holds it (`library_reads_of_no_open` must not take it twice:
/// the lock is not reentrant, and a second `lock()` on the same thread would wait for itself forever).
struct OriginalOpenLock(#[allow(dead_code)] std::sync::MutexGuard<'static, ()>);
impl Drop for OriginalOpenLock { fn drop(&mut self) { HOLDS_ORIGINAL_OPEN.with(|h| h.set(h.get() - 1)); } }
fn lock_original_open() -> OriginalOpenLock {
    if holds_library() && HOLDS_ORIGINAL_OPEN.with(|h| h.get()) == 0 {
        crate::profile::line("ok-extract: OUR BUG -- an original card's lock asked for under a library hold (hold_library: \
            the lock comes first); an open waiting to switch libraries would wait for this thread and it for the open".into());
    }
    let guard = ORIGINAL_OPEN.lock().unwrap_or_else(|e| e.into_inner());
    HOLDS_ORIGINAL_OPEN.with(|h| h.set(h.get() + 1));
    OriginalOpenLock(guard)
}
/// **Reading the base library for no open, with no original card's open reconfiguring the process meanwhile.** An
/// original card's open changes what every thread sees while it runs, all of it process-wide and all of it under
/// `ORIGINAL_OPEN`: its zipmod fallback and narrow view (`with_zipmods_view`), or the library switched off altogether
/// for a card the library must not answer (`without_library`). Work that only reads the library for an OK card -- the
/// game thread's clothes rules, `clothing_rules::load_uncached` -- took neither the lock nor the precaution, and an
/// open beside it decided its answer: C000's mods all came back unanswered and her one-piece read as two pieces
/// (`portable_rules_are_native_and_remain_available_offline`, red only beside other tests, 2026-12-21). So: the
/// lock, unless this thread already holds it, and outside every open (`outside_opens_scope`) for good measure.
#[must_use]
pub(crate) fn library_reads_of_no_open() -> LibraryReadsOfNoOpen {
    // The lock first, then the flag: dropped in field order, the flag (declared first) is put back before the lock
    // lets the next open in.
    // Not under a library hold: an original card's open waiting to switch holds this lock and waits for that hold.
    let lock = (HOLDS_ORIGINAL_OPEN.with(|h| h.get()) == 0 && !holds_library()).then(lock_original_open);
    LibraryReadsOfNoOpen { _outside: outside_opens_scope(), _lock: lock }
}
pub(crate) struct LibraryReadsOfNoOpen { _outside: OutsideOpens, _lock: Option<OriginalOpenLock> }
#[cfg(test)]
mod library_gate_tests {
    use super::*;
    use std::{sync::mpsc::channel, time::{Duration, Instant}};
    fn lib(name: &str) -> PathBuf { crate::repo_root().join("Content/IndependentResources").join(name) }
    fn is(lib: &Path) -> bool { active().is_some_and(|s| crate::gamefs::normalize(&s.dir) == crate::gamefs::normalize(lib)) }
    fn until(what: &str, mut done: impl FnMut() -> bool) {
        let t = Instant::now();
        while !done() { assert!(t.elapsed() < Duration::from_secs(60), "never happened: {what}"); std::thread::sleep(Duration::from_millis(5)); }
    }

    /// Whichever library is being read, the other one waits for the read and the same one does not; a hold inside a
    /// hold is free, and one for the other library puts the outer one's back. Pool threads too.
    ///   cargo test --release --lib -- --ignored a_library_switch_waits
    #[test]
    #[ignore = "switches the process-wide base library (base_v1 and base_kk1): run alone"]
    fn a_library_switch_waits_for_the_reads_of_the_other() {
        for (one, two) in [(lib("base_v1"), lib("base_kk1")), (lib("base_kk1"), lib("base_v1"))] {
            let read = hold_library(&one).unwrap().expect("a base library");
            let other = { let two = two.clone(); std::thread::spawn(move || { let _h = hold_library(&two).unwrap(); is(&two) }) };
            let (tx, rx) = channel();
            { let two = two.clone(); rayon::spawn(move || { let _h = hold_library(&two).unwrap(); tx.send(is(&two)).unwrap(); }); }
            until("the other two wait", || GATE.lock().unwrap().switching == 2);
            let t = Instant::now();
            { let one = one.clone(); std::thread::spawn(move || drop(hold_library(&one).unwrap())).join().unwrap(); }
            assert!(t.elapsed() < Duration::from_secs(2), "a read of the library in use waited for the switch: {:?}", t.elapsed());
            { let _again = hold_library(&one).unwrap(); assert!(is(&one)); }
            assert!(is(&one) && !other.is_finished(), "the library was switched under a read");
            drop(read);
            assert!(other.join().unwrap() && rx.recv().unwrap(), "and switched once it was over");
            { let _outer = hold_library(&one).unwrap();
              { let _inner = hold_library(&two).unwrap(); assert!(is(&two), "a hold inside a hold"); }
              assert!(is(&one), "the outer hold's library is put back"); }
            let gate = GATE.lock().unwrap();
            assert_eq!((gate.readers, gate.switching), (0, 0));
        }
    }

    /// **A Koikatsu 1 card opening and everything that reads the Sunshine library beside it, in both orders, give what
    /// each gives alone**: 1-on-1 hand items (`okmodel_view`, Studio's objects take the same road), an OK card's open,
    /// its clothes rules and its missing items. Reverse: let `wait_for_library` return at once.
    ///   OK_TEST_GAME_ROOT=.. cargo test --release --lib -- --ignored --nocapture reads_of_two_libraries
    #[test]
    #[ignore = "opens local cards from both base libraries (OK_TEST_GAME_ROOT): run alone"]
    fn reads_of_two_libraries_beside_each_other_are_the_reads_alone() {
        let (kks, kk) = (lib("base_v1"), lib("base_kk1"));
        std::env::set_var("OK_BASE_LIBRARY", &kks);
        // Nothing kept from an earlier read may answer for a later one.
        std::env::set_var("OK_NO_VIEW_MEMO", "1");
        std::env::set_var("OK_NOCACHE", "1");
        let game = crate::test_support::game_path("");
        let kk1_card = std::env::var_os("OK_GATE_KK1_CARD").map(PathBuf::from).unwrap_or_else(|| crate::repo_root().join("ref/png/洛天依公式服 (2).png"));
        let ok_card = crate::repo_root().join("Content/CharacterCards/CrowdAPNG/C000.png");
        assert!(crate::card::card_is_kk(&std::fs::read(&kk1_card).unwrap()) && is_library_card(&ok_card), "the two cards");
        fn fresh() { crate::unity::release_bundle_caches(); crate::clear_entry_memo(); }
        let open = |game: PathBuf, card: PathBuf| move || -> Vec<String> {
            fresh();
            let (g, p) = (std::ffi::CString::new(game.to_string_lossy().as_ref()).unwrap(), std::ffi::CString::new(card.to_string_lossy().as_ref()).unwrap());
            let (mut out, mut err) = (std::ptr::null_mut(), vec![0i8; 2048]);
            let st = unsafe { crate::ffi::session_open(g.as_ptr(), p.as_ptr(), 0, &mut out, err.as_mut_ptr(), err.len() as i32) };
            assert!(st == 0 && !out.is_null(), "{}: {}", card.display(), unsafe { std::ffi::CStr::from_ptr(err.as_ptr()) }.to_string_lossy());
            crate::test_support::parts_digest(&*unsafe { Box::from_raw(out) })
        };
        let kk1_open = open(game.clone(), kk1_card);
        let ok_open = open(PathBuf::new(), ok_card.clone());
        // `midway` runs after the first item: the rest of this one read must not notice what it started.
        let items = |lib: PathBuf| move |midway: &mut dyn FnMut()| -> Vec<String> {
            fresh();
            let list: serde_json::Value = serde_json::from_slice(&std::fs::read(lib.join("h/caress_items.json")).unwrap()).unwrap();
            crate::okmodel_view::with_library(&lib, || {
                let mut out = Vec::new();
                for (i, item) in list["items"].as_array().unwrap().iter().take(4).enumerate() {
                    fresh();
                    let (model, prefab) = (item["model"].as_str().unwrap(), item["prefab"].as_str().unwrap());
                    let session = crate::okmodel_view::ModelView::open(&lib, id_from_hex(model).unwrap())?.prefab_session(prefab, false)?;
                    out.push(format!("item {model} {prefab}"));
                    out.extend(crate::test_support::parts_digest(&session));
                    if i == 0 { midway(); }
                }
                Ok(out)
            }).unwrap()
        };
        let items = items(kks.clone());
        let facts = { let card = ok_card.clone(); move || -> Vec<String> {
            fresh();
            vec![format!("{:?}", crate::clothing_rules::load_uncached(Path::new(""), &card, 0).unwrap()),
                format!("{:?}", crate::outfit_gaps::scan(Path::new(""), &card).unwrap())]
        } };
        let timed = |f: &dyn Fn() -> Vec<String>| { let t = Instant::now(); let v = f(); (v, t.elapsed().as_millis()) };
        let (kk1_alone, kk1_ms) = timed(&kk1_open);
        let (items_alone, items_ms) = timed(&|| items(&mut || {}));
        let (ok_alone, ok_ms) = timed(&ok_open);
        let (facts_alone, facts_ms) = timed(&facts);
        assert!(kk1_alone.len() > 20 && ok_alone.len() > 20 && items_alone.len() > 4);
        println!("GATE alone: kk1 card {kk1_ms} ms ({} parts), items {items_ms} ms, OK card {ok_ms} ms, rules and gaps {facts_ms} ms", kk1_alone.len());
        let mut wrong = Vec::new();
        let mut check = |what: &str, got: &[String], alone: &[String]| {
            let n = if got.len() != alone.len() { got.len().abs_diff(alone.len()) } else { got.iter().zip(alone).filter(|(a, b)| a != b).count() };
            println!("GATE {what}: {n} different of {}", alone.len());
            if n > 0 { wrong.push(what.to_owned()); }
        };
        // The Koikatsu 1 card first: the others begin while it reads its library.
        for (what, read, alone) in [("items", Box::new({ let i = items.clone(); move || i(&mut || {}) }) as Box<dyn Fn() -> Vec<String> + Send>, &items_alone),
            ("OK card", Box::new(ok_open.clone()), &ok_alone), ("rules and gaps", Box::new(facts.clone()), &facts_alone)] {
            let card = { let open = kk1_open.clone(); std::thread::spawn(move || open()) };
            until("the card reads base_kk1", || is(&kk));
            std::thread::sleep(Duration::from_millis(250));
            let beside = std::thread::spawn(move || read());
            check(&format!("kk1 card, then {what}: the card"), &card.join().unwrap(), &kk1_alone);
            check(&format!("kk1 card, then {what}: {what}"), &beside.join().unwrap(), alone);
        }
        // The other order: the card begins while they read theirs.
        let mut card = None;
        let got = items(&mut || {
            let open = kk1_open.clone();
            card = Some(std::thread::spawn(move || open()));
            std::thread::sleep(Duration::from_millis(500));
        });
        check("items, then kk1 card: items", &got, &items_alone);
        check("items, then kk1 card: the card", &card.unwrap().join().unwrap(), &kk1_alone);
        for (what, read, alone, wait) in [("OK card", Box::new(ok_open.clone()) as Box<dyn Fn() -> Vec<String> + Send>, &ok_alone, 150),
            ("rules and gaps", Box::new(facts.clone()), &facts_alone, 15)] {
            let first = std::thread::spawn(move || read());
            until("it reads base_v1", || is(&kks));
            std::thread::sleep(Duration::from_millis(wait));
            let card = { let open = kk1_open.clone(); std::thread::spawn(move || open()) };
            check(&format!("{what}, then kk1 card: {what}"), &first.join().unwrap(), alone);
            check(&format!("{what}, then kk1 card: the card"), &card.join().unwrap(), &kk1_alone);
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// **The working card an OK card is edited as is drawn with the settings she opens with**, whatever the installation
    /// beside it says: her pictures are as large, sampled alike, and her colliders the same. C012 has no record of KSOX's
    /// size limit, and an installation that says `Original` halved her iris. OK_LIVE_CARDS: OK cards.
    /// Reverse: OK_TEST_NO_SETTINGS=1 (red for a card that differs from this installation).
    #[test]
    #[ignore = "opens local cards (OK_LIVE_CARDS, OK_TEST_GAME_ROOT)"]
    fn a_working_card_keeps_the_settings_of_the_ok_card() {
        std::env::set_var("OK_BASE_LIBRARY", lib("base_v1"));
        let game = crate::test_support::game_path("");
        let work = std::env::temp_dir().join(format!("ok-settings-{}.png", std::process::id()));
        let mut wrong = Vec::new();
        for card in std::fs::read_to_string(std::env::var("OK_LIVE_CARDS").unwrap()).unwrap().lines().map(|l| l.trim()).filter(|l| !l.is_empty()) {
            let bytes = std::fs::read(card).unwrap();
            let made = working_card(&bytes).unwrap();
            assert!(png_chunk(&made, CARD_CHUNK).is_none() && working_card(&made).unwrap() == made, "a working card is itself");
            let said: BTreeMap<String, String> = serde_json::from_slice(png_chunk(&made, SETTINGS_CHUNK).unwrap()).unwrap();
            println!("SETTINGS {card}: {:?}, KSOX {:?}", said.keys().collect::<Vec<_>>(), said.get("bepinex/config/ksox.cfg").and_then(|t| t.lines().find(|l| l.starts_with("Texture size limit"))));
            std::fs::write(&work, &made).unwrap();
            let open = |game: &Path, card: &Path| -> crate::session::OkSession {
                let (g, p) = (std::ffi::CString::new(game.to_string_lossy().as_ref()).unwrap(), std::ffi::CString::new(card.to_string_lossy().as_ref()).unwrap());
                let (mut out, mut err) = (std::ptr::null_mut(), vec![0i8; 2048]);
                let st = unsafe { crate::ffi::session_open(g.as_ptr(), p.as_ptr(), 0, &mut out, err.as_mut_ptr(), err.len() as i32) };
                assert!(st == 0 && !out.is_null(), "{}: {}", card.display(), unsafe { std::ffi::CStr::from_ptr(err.as_ptr()) }.to_string_lossy());
                *unsafe { Box::from_raw(out) }
            };
            let (hers, edited) = (open(Path::new(""), Path::new(card)), open(&game, &work));
            let size = |p: &crate::session::SessionPart| p.png.as_deref().and_then(|b| crate::teximg::load_from_memory(b).ok()).map(|i| (i.width(), i.height()));
            let mut left: Vec<_> = edited.parts.iter().collect();
            let mut seen = 0;
            for p in hers.parts.iter().filter(|p| matches!(p.role.as_str(), "head" | "body")) {
                let Some(i) = left.iter().position(|q| q.role == p.role && q.name == p.name) else { println!("SETTINGS   {} is not in the working card", p.name); continue };
                let q = left.remove(i);
                seen += 1;
                if size(p) != size(q) || p.runtime_textures.get("_MainTex") != q.runtime_textures.get("_MainTex") { wrong.push(format!("{card} {}: {:?} {:?}", p.name, size(p), size(q))); }
            }
            if format!("{:?}", hers.collider_settings) != format!("{:?}", edited.collider_settings) { wrong.push(format!("{card}: colliders")); }
            println!("SETTINGS   {seen} parts compared");
            assert!(seen > 5);
        }
        let _ = std::fs::remove_file(&work);
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// **An OK card opening while an original card opens beside it (both of the same library) has every part and picture
    /// she has alone, and so has the other**: the original's zipmod fallback and narrow view are process-wide, and are
    /// not hers (`gamefs::not_this_opens`). OK_BESIDE_CARDS: a list of OK cards. Reverse: OK_TEST_SHARED_VIEW=1.
    ///   OK_TEST_GAME_ROOT=.. cargo test --release --lib -- --ignored --nocapture an_ok_card_beside_an_original
    #[test]
    #[ignore = "opens local cards beside each other (OK_TEST_GAME_ROOT): run alone"]
    fn an_ok_card_beside_an_original_card_is_the_one_alone() {
        std::env::set_var("OK_BASE_LIBRARY", lib("base_v1"));
        let game = crate::test_support::game_path("");
        let cards = crate::repo_root().join("Content/CharacterCards/CrowdAPNG");
        let list: Vec<PathBuf> = std::env::var_os("OK_BESIDE_CARDS").map(|f| std::fs::read_to_string(f).unwrap().lines().map(PathBuf::from).collect())
            .unwrap_or_else(|| ["C000.png", "C012.png", "C025.png"].iter().map(|n| cards.join(n)).collect());
        let dir = std::env::temp_dir().join(format!("ok-beside-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let original = dir.join("working.png");
        std::fs::write(&original, working_card(&std::fs::read(cards.join("C050.png")).unwrap()).unwrap()).unwrap();
        let open = |game: PathBuf, card: PathBuf| move || -> Vec<String> {
            let (g, p) = (std::ffi::CString::new(game.to_string_lossy().as_ref()).unwrap(), std::ffi::CString::new(card.to_string_lossy().as_ref()).unwrap());
            let (mut out, mut err) = (std::ptr::null_mut(), vec![0i8; 2048]);
            let st = unsafe { crate::ffi::session_open(g.as_ptr(), p.as_ptr(), 0, &mut out, err.as_mut_ptr(), err.len() as i32) };
            if st != 0 || out.is_null() { return vec![format!("not opened: {}", unsafe { std::ffi::CStr::from_ptr(err.as_ptr()) }.to_string_lossy())]; }
            crate::test_support::parts_digest(&*unsafe { Box::from_raw(out) })
        };
        fn fresh() { crate::unity::release_bundle_caches(); crate::clear_entry_memo(); }
        let beside = open(game.clone(), original);
        beside(); fresh();
        let t = Instant::now(); let beside_alone = beside(); let long = t.elapsed();
        let mut wrong = Vec::new();
        for card in &list {
            let name = card.file_name().unwrap().to_string_lossy().into_owned();
            let ok = open(PathBuf::new(), card.clone());
            fresh(); let alone = ok();
            fresh(); assert!(ok() == alone, "{name}: two opens alone are not the same");
            for (first, wait) in [("original", 1), ("original", 3), ("original", 6), ("OK card", 1), ("OK card", 3)] {
                fresh();
                let wait = long * wait / 10;
                let (a, b): (Vec<String>, Vec<String>) = if first == "original" {
                    let other = { let o = beside.clone(); std::thread::spawn(move || o()) }; std::thread::sleep(wait);
                    let mine = ok(); (mine, other.join().unwrap())
                } else {
                    let mine = { let o = ok.clone(); std::thread::spawn(move || o()) }; std::thread::sleep(wait);
                    let other = beside(); (mine.join().unwrap(), other)
                };
                for (who, got, alone) in [("OK card", &a, &alone), ("original", &b, &beside_alone)] {
                    let gone: Vec<_> = alone.iter().filter(|l| !got.contains(l)).collect();
                    println!("BESIDE {name}, {first} first by {wait:?}: the {who} has {} of {}, {} not as alone {:?}", got.len(), alone.len(), gone.len(),
                        gone.iter().take(3).map(|l| l.chars().take(90).collect::<String>()).collect::<Vec<_>>());
                    if !gone.is_empty() || got.len() != alone.len() { wrong.push(format!("{name}: {who}, {first} first")); }
                }
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
#[cfg(test)]
pub(crate) fn holds_original_open() -> bool { HOLDS_ORIGINAL_OPEN.with(|h| h.get()) > 0 }

/// **A stand-in for an original card opening on another thread**, for the tests that check that some reader of the
/// library or the mods (on a thread of no open) is not decided by it. While `work` runs on a thread of its own, this
/// thread holds `ORIGINAL_OPEN` and puts up what such an open puts up process-wide: a zipmod fallback whose
/// installation is `install` (an empty folder will do) and a narrow view that holds no archive. It keeps them up until
/// `work` is done or `hold` has passed, then takes them down and lets go of the lock, and returns `work`'s answer.
/// Work that waits for the lock (`library_reads_of_no_open`) answers after the stand-in is gone; work that does not
/// answers under it. **It sets process-wide state: only `#[ignore]` tests may use it, run alone.**
#[cfg(test)]
pub(crate) fn beside_a_stand_in_original_open<R: Send + 'static>(install: &Path, hold: std::time::Duration,
    work: impl FnOnce() -> R + Send + 'static) -> R {
    let open = lock_original_open();
    // And the process-wide "a card is opening" count a real open raises (`OpeningGuard`), under which
    // `gamefs::may_really_open` refuses, on every thread, an archive the view does not name.
    let opening = OpeningGuard::new();
    crate::gamefs::set_fallback(vec![crate::gamefs::Fallback { root: install.to_path_buf(), loose_mods: false,
        files: Vec::new(), installation: true, settings: true }]);
    crate::gamefs::set_narrow_mods(Some(crate::gamefs::NarrowMods::new(install, &[], &[])));
    let worker = std::thread::spawn(work);
    let t = std::time::Instant::now();
    while !worker.is_finished() && t.elapsed() < hold { std::thread::sleep(std::time::Duration::from_millis(20)); }
    crate::gamefs::set_narrow_mods(None);
    crate::gamefs::set_fallback(Vec::new());
    drop(opening);
    drop(open);
    worker.join().unwrap()
}
thread_local! { static SEES_FALLBACK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// A thread outside every open's pack that still reads the zipmod fallback (gamefs::fallback_roots): the scan pool of an
/// open with no pack (an original card with its zipmods beside it), see `pack_parallel`.
pub fn sees_fallback() -> bool { SEES_FALLBACK.with(|o| o.get()) }
/// Scopes of the opens running now (the fallback for a thread outside every open's pool).
static ACTIVE_SCOPES: Mutex<Vec<std::sync::Weak<PackScope>>> = Mutex::new(Vec::new());
/// The pack of the open this thread works for: its own, else the only one open (a rayon worker outside every open's
/// pool while one card opens). Several open and none on this thread: none, and said once. Any other thread works for no
/// open, a job of one being handed its pack (enter_pack_scope): the game thread's clothes rules, scanning the whole tree
/// while a card opened in the background, were counted as that card's reads, its strict open failed on gaps it did not
/// have and the rules came from its pack (2026-11-05).
pub fn pack_scope() -> Option<Arc<PackScope>> {
    if let Some(s) = own_scope() { return Some(s); }
    if OUTSIDE_OPENS.with(|o| o.get()) || rayon::current_thread_index().is_none() { return None; }
    let mut active = ACTIVE_SCOPES.lock().unwrap_or_else(|e| e.into_inner());
    active.retain(|w| w.strong_count() > 0);
    match active.len() {
        0 => None,
        // An original card opening beside it has workers on the shared pool too, and no pack to be told by.
        1 if card_open_in_progress() => None,
        1 => active[0].upgrade(),
        _ => {
            static SAID: AtomicBool = AtomicBool::new(false);
            if !SAID.swap(true, Ordering::Relaxed) { eprintln!("ok-extract: a card pack was read outside its open's threads while several cards open (pack_parallel missing) at{}", std::backtrace::Backtrace::force_capture()); }
            None
        }
    }
}
/// Runs parallel work of the current open (its rayon iterators) in its own pool, whose threads carry its pack. No open on
/// this thread: in a pool whose threads belong to no open. On rayon's global pool a scan of the whole tree was handed the
/// only card opening at the time, whose strict open then failed on gaps that were not its own (a rayon thread stays).
pub fn pack_parallel<R: Send>(work: impl FnOnce() -> R + Send) -> R {
    let Some(scope) = own_scope() else {
        // A thread of no open: on rayon's shared workers its scan of the whole mods tree counted as the reads of whichever
        // card was opening alone, whose strict open then failed on thousands of gaps it did not have (the ok-extract tests,
        // run in parallel, 2026-11-07). A worker of the shared pool stays: it may be a job of that open.
        if rayon::current_thread_index().is_some() { return work(); }
        // An open without a pack (an original card, its zipmods beside it) scans the tree its zipmod fallback extends. The
        // pool below does not see that fallback (the prewarm's threads must not take a card's), so the scan lost the card's
        // own zipmods: their GUIDs read as none and 花火's skirt, gloves and ornaments went missing (2026-11-12). Its scans
        // go to a pool that belongs to no pack either but reads the fallback.
        if !is_outside_opens() && crate::gamefs::fallback_active() {
            static WITH_FALLBACK: std::sync::OnceLock<Option<rayon::ThreadPool>> = std::sync::OnceLock::new();
            let pool = WITH_FALLBACK.get_or_init(|| rayon::ThreadPoolBuilder::new().num_threads(crate::cpu_threads().max(2))
                .thread_name(|i| format!("OKFallbackScan{i}")).start_handler(|_| { mark_outside_opens(); SEES_FALLBACK.with(|o| o.set(true)); }).build().ok());
            return match pool { Some(pool) => pool.install(work), None => work() };
        }
        static OUTSIDE: std::sync::OnceLock<Option<rayon::ThreadPool>> = std::sync::OnceLock::new();
        let pool = OUTSIDE.get_or_init(|| rayon::ThreadPoolBuilder::new().num_threads(crate::cpu_threads().max(2))
            .thread_name(|i| format!("OKOutsideOpens{i}")).start_handler(|_| mark_outside_opens()).build().ok());
        return match pool { Some(pool) => pool.install(work), None => work() };
    };
    let pool = scope.pool.get_or_init(|| {
        let weak = Arc::downgrade(&scope);
        let workers = crate::cpu_threads().max(2);
        rayon::ThreadPoolBuilder::new().num_threads(workers).thread_name(|i| format!("OKCardPack{i}"))
            .start_handler(move |_| POOL_SCOPE.with(|c| *c.borrow_mut() = weak.clone())).build().ok()
    });
    match pool {
        // Already one of its pool's threads: stay.
        Some(pool) if pool.current_thread_index().is_some() => work(),
        Some(pool) => pool.install(work),
        None => work(),
    }
}

#[cfg(test)]
mod pack_scope_threads {
    use super::*;
    /// Work ahead of an open charges nothing it could not answer, the step that draws does -- and the count still moves in
    /// between, or a memo keeps the empty answer and that step never asks.
    #[test]
    fn work_ahead_of_an_open_charges_no_gap_and_the_step_that_draws_does() {
        let strict = std::sync::Arc::new(crate::okstrict::Strict::default());
        let _in = super::enter_pack_scope(Some(std::sync::Arc::new(PackScope { strict: Some(strict.clone()), ..scope() })));
        let before = crate::okstrict::gaps_on_thread();
        crate::okstrict::ahead(|| crate::okstrict::gap(|| "looked ahead".into()));
        assert!(strict.gaps().is_empty(), "{:?}", strict.gaps());
        assert_eq!(crate::okstrict::gaps_on_thread(), before + 1);
        crate::okstrict::gap(|| "drawn".into());
        assert_eq!(strict.gaps(), vec!["drawn".to_owned()]);
    }
    fn scope() -> PackScope {
        PackScope { overlay: crate::gamefs::replay_overlay_of(Default::default()), store: None, identity: String::new(), mods_identity: String::new(),
            fallback_used: AtomicBool::new(false), pool: std::sync::OnceLock::new(), tree: None, tree_identity: String::new(), strict: None }
    }
    #[test]
    fn a_thread_of_its_own_is_not_the_open_of_another() {
        let mount = mount_scope(scope());
        assert!(pack_scope().is_some_and(|s| Arc::ptr_eq(&s, &mount.scope)), "the opening thread has its own");
        assert!(std::thread::spawn(|| pack_scope().is_none()).join().unwrap(), "a thread outside the open is handed nothing");
        let handed = current_pack_scope();
        let mine = mount.scope.clone();
        assert!(std::thread::spawn(move || {let _pack = enter_pack_scope(handed);pack_scope().is_some_and(|s| Arc::ptr_eq(&s, &mine))}).join().unwrap(),
            "a job the open starts is given its pack");
    }
    #[test]
    fn parallel_work_of_no_open_is_not_the_open_of_another() {
        let mount = mount_scope(scope());
        let scan = std::thread::spawn(|| pack_parallel(|| { use rayon::prelude::*; (0..64).into_par_iter().map(|_| pack_scope().is_none()).all(|none| none) }));
        assert!(scan.join().unwrap(), "a scan by a thread outside the open reads for nobody");
        drop(mount);
    }
}

/// Identity of the open card's own `okLt` answers ("" when it has none, or outside an open). What a view memoises is
/// built from these, so every memo whose value can depend on them keys on this **as well as** on the pack: two
/// children of the same parents mount the same pack and answer differently (`PackScope::tree_identity`).
pub fn mounted_answers_identity() -> String {
    match pack_scope() { Some(scope) => scope.tree_identity.clone(), None => String::new() }
}

static MOUNTED_PACK: Mutex<String> = Mutex::new(String::new());
/// Identity of the card pack mounted over the library right now ("" when none): per-process memos of what the
/// library serves must not mix two cards' own zipmods.
pub fn mounted_pack_identity() -> String {
    if let Some(scope) = pack_scope() { return scope.identity.clone(); }
    if is_outside_opens() { return String::new(); }
    MOUNTED_PACK.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
static MOUNTED_PACK_MODS: Mutex<String> = Mutex::new(String::new());
/// Identity of what the mounted card pack serves under mods/ ("" when none). Memos of the mods tree (manifest scans,
/// GUID lookups, uncensor sources) key on this instead of the whole pack, so opening another card that adds no
/// zipmods of its own reuses them instead of rescanning ~7000 zipmods.
pub fn mounted_pack_mods_identity() -> String {
    if let Some(scope) = pack_scope() { return scope.mods_identity.clone(); }
    if is_outside_opens() { return String::new(); }
    MOUNTED_PACK_MODS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
/// Models in the last mounted OK card pack (diagnostics).
pub static LAST_PACK_MODELS: AtomicU64 = AtomicU64::new(0);
pub struct PackMount { scope: Arc<PackScope>, previous: Option<Arc<PackScope>> }
impl PackMount {
    /// The OK card's strict open (okstrict.rs).
    pub fn strict(&self) -> Option<Arc<crate::okstrict::Strict>> { self.scope.strict.clone() }
}
impl Drop for PackMount {
    fn drop(&mut self) {
        PACK_SCOPE.with(|c| *c.borrow_mut() = self.previous.take());
        ACTIVE_SCOPES.lock().unwrap_or_else(|e| e.into_inner()).retain(|w| w.upgrade().is_some_and(|s| !Arc::ptr_eq(&s, &self.scope)));
    }
}

/// `library_card` plus the card's own pack (`okLc`), replacing earlier ones.
pub fn library_card_with_pack(original: &[u8], payload: &[u8], pack: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let card = library_card(original, payload)?;
    let Some(pack) = pack else { return Ok(card) };
    let (iend, _) = crate::portable::png_snapshot(&card)?;
    let mut out = card[..iend].to_vec();
    out.extend_from_slice(&(pack.len() as u32).to_be_bytes());
    let mut chunk = PACK_CHUNK.to_vec();
    chunk.extend_from_slice(pack);
    out.extend_from_slice(&chunk);
    out.extend_from_slice(&crc32fast::hash(&chunk).to_be_bytes());
    out.extend_from_slice(&card[iend..]);
    Ok(out)
}

/// Derived, deletable cache of sessions built from the library (a library
/// card opens in seconds the first time, instantly afterwards). Keyed by the
/// card bytes, outfit, requested clothes states and the library identity.
/// Opens read and write the open cache (not under OK_NOCACHE).
pub fn session_cache_enabled() -> bool { session_cache_dir().is_some() }
fn session_cache_dir() -> Option<PathBuf> {
    if std::env::var_os("OK_NOCACHE").is_some() { return None; }
    session_cache_location()
}
/// Claim on building one open-cache entry (`<key>.warming` in the cache folder), so the reader and the warm processes
/// never build the same entry at once. None: another live process holds it. Removed on drop.
pub struct WarmClaim(PathBuf, String);
impl Drop for WarmClaim {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        HELD_CLAIMS.lock().unwrap_or_else(|e| e.into_inner()).retain(|k| *k != self.1);
    }
}
/// Keys this process has claimed: its own claim is never waited for (ok-card-warm claims, then opens).
static HELD_CLAIMS: Mutex<Vec<String>> = Mutex::new(Vec::new());
fn claim_held_here(key: &str) -> bool { HELD_CLAIMS.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|k| k == key) }
pub fn claim_warming(key: &str) -> Option<WarmClaim> {
    if claim_held_here(key) { return None; }
    let dir = session_cache_location()?;
    let claim = dir.join(format!("{key}.warming"));
    let _ = std::fs::create_dir_all(&dir);
    // A claim older than 3 minutes belongs to a process that died mid-build.
    let stale = std::fs::metadata(&claim).and_then(|m| m.modified()).ok()
        .and_then(|t| std::time::SystemTime::now().duration_since(t).ok()).is_some_and(|age| age > std::time::Duration::from_secs(180));
    if stale { let _ = std::fs::remove_file(&claim); }
    std::fs::OpenOptions::new().write(true).create_new(true).open(&claim).ok()?;
    HELD_CLAIMS.lock().unwrap_or_else(|e| e.into_inner()).push(key.to_owned());
    Some(WarmClaim(claim, key.to_owned()))
}
/// Waits while another process (ok-card-warm) holds the `<key>.warming` claim for this entry, up to 30 s. True when
/// it waited (the entry may be in the cache now). A claim older than 3 minutes is a dead process's and is ignored.
pub fn wait_for_warming(key: &str) -> bool {
    if claim_held_here(key) { return false; }
    let Some(claim) = session_cache_dir().map(|d| d.join(format!("{key}.warming"))) else { return false };
    let fresh = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok()
        .and_then(|t| std::time::SystemTime::now().duration_since(t).ok()).is_some_and(|age| age < std::time::Duration::from_secs(180));
    if !fresh(&claim) { return false; }
    let start = std::time::Instant::now();
    while fresh(&claim) && start.elapsed() < std::time::Duration::from_secs(30) { std::thread::sleep(std::time::Duration::from_millis(40)); }
    eprintln!("ok-extract: waited {:.2}s for the warm process building {key}", start.elapsed().as_secs_f64());
    true
}
/// Where the game keeps opened OK cards (also when this process itself runs with OK_NOCACHE).
/// Answers about the archives the active library records (each archive's GUIDs, its MaterialEditor section), kept
/// across processes: a recorded archive cannot change while the library's index is unchanged, and the first card of
/// every process read ~7000 manifests again for them (~1 s). Keyed by the library folder, its index files' sizes and
/// times, and `what` with its own version; a missing or unreadable file is just rebuilt.
fn library_scan_path(what: &str) -> Option<PathBuf> {
    use sha2::Digest;
    let lib = active_dir()?;
    let mut h = sha2::Sha256::new();
    h.update(crate::gamefs::normalize(&lib).as_bytes());
    for f in ["oklib.json", "sources.okidx", "converted.tsv"] {
        let m = std::fs::metadata(lib.join(f)).ok()?;
        h.update(m.len().to_le_bytes());
        h.update(format!("{:?}", m.modified().ok()).as_bytes());
    }
    h.update(what.as_bytes());
    Some(session_cache_location()?.join("library-scans").join(format!("{what}-{}.bin", hex(&h.finalize()[..12]))))
}
pub fn library_scan_load<T: serde::de::DeserializeOwned>(what: &str) -> Option<T> {
    bincode::deserialize(&std::fs::read(library_scan_path(what)?).ok()?).ok()
}
pub fn library_scan_save<T: serde::Serialize>(what: &str, value: &T) {
    let Some(path) = library_scan_path(what) else { return };
    let Ok(bytes) = bincode::serialize(value) else { return };
    let _ = std::fs::create_dir_all(path.parent().unwrap_or(&path));
    static WRITES: AtomicU64 = AtomicU64::new(0);
    let tmp = path.with_extension(format!("{}.{}.tmp", std::process::id(), WRITES.fetch_add(1, Ordering::Relaxed)));
    if std::fs::write(&tmp, bytes).is_ok() && std::fs::rename(&tmp, &path).is_err() { let _ = std::fs::remove_file(&tmp); }
}
/// The folder of the disk caches (opened cards, derived library textures, library scans): none unless
/// `OK_LIBRARY_CACHE` names one. Since 2026-10-28 an OK card opens from itself and the library every time (it used to
/// default to %LOCALAPPDATA%\OpenKoikatsu\oklib-cache).
pub fn session_cache_location() -> Option<PathBuf> {
    std::env::var_os("OK_LIBRARY_CACHE").map(PathBuf::from)
}
/// Bump when extraction changes what an opened card contains (material/shader resolution, baked textures): cached
/// sessions are keyed by the card and the library only, so they would keep the old result.
/// 2: xukmi studio-alpha Material Editor shaders are applied (translucent hair-shadow overlays).
/// 3: hair parts with id 0 are loaded (vanilla back hair 0 "ロングヘア" was skipped as if empty).
/// 4: small streamed textures keep their .resS texels (the inline-array repair replaced them with header bytes; 85
///    textures in 37 vanilla bundles, e.g. co_top_00, bo_hair_b_00, mt_eye_white_00).
/// 5: hair under cf_J_FaceUp_ty gets its world geometry at open (it stayed head-local at the origin).
/// 6: parts of Unity Standard-family materials with _EMISSION keep their _EmissionMap (shader_textures).
/// 7: lightmapped map renderers carry their lightmap UVs (uv4), index and texture (okmodel_view::bake_lightmap).
/// 8: (C master) accessory DynamicBones take the card's DynamicBoneEditor parameters (weight, damping, elasticity, stiffness...).
/// 8: (E duo) an OK Studio eye set's moving gag eye carries its animation values (eye_set::apply_gag_animation) and whole
///    sprite sheet.
/// 9: the E (duo) line, above C master's 8: both lines share LOCALAPPDATA/OpenKoikatsu/oklib-cache, so one number
///    must not mean two different opens.
/// 10: C master and E duo merged (both 8s together); above either line's own number.
/// 11: Standard materials keep their _MetallicGlossMap (with _METALLICGLOSSMAP) and Studio map parts their reflection
///     probe atlas (`_OKReflection`).
/// 12: (E duo) Studio map parts take their Animators' material values at the clip's first frame, not only the steady
///     ones; inactive time-of-day parts (SunLightInfo visibleList) come with the map.
/// 13: Studio MDK keeps its authored normal, parallax, metallic and emission slots.
///     Directional lightmaps carry the direction/rebalancing texture separately.
/// 14: Studio Standard/MDK/particle Texture2D and baked lightmap rows follow rendering UVs.
/// 15: Studio renderers carry their native shadow casting mode, layer and enabled state.
/// 18: static and settled Animator activeSelf gate each prefab renderer instance through its ancestors.
/// 21: a Standard map part takes the reflection probe whose box intersects its bounds (was: holds its centre).
/// 22: interleaved records keep uv0 (offset+8 is the next channel). 23: built-in primitives and sky domes (_OKSkyCube).
/// 24: KK_InvisibleBody hides the body, head and hair parts.
/// 25: tiled main UVs (beyond ±8, a Studio floor's 0..10) are kept instead of zeroed; Studio main_item_studio main
/// texture and colour mask follow the (u, 1-v) rows. 26: not main_item_studio_add (its rows were already right).
/// 27: coincident opaque/masked layers (Material Editor copies, duplicated accessories) step outward in draw order.
/// 28: including an accessory's private-rig source mesh, which every pose is skinned from.
/// 29: the geometry stays put again; parts carry their draw layer and the engine orders them (OpaqueSortPriority).
/// 30-32: the skin and clothes keep their liquid textures (_liquidmask, _Texture2, _Texture3) for the H scene's semen.
/// 33: native ForgeSkin/KKUSS draw settings, glasses _GlassRamp/V-flip, and character card plugins.
/// 34: Lux Water parts take their renderer's own material and _BumpMap (the lighthouse's sea per time of day).
/// 36: Standard parts take their renderer's own material; Standard's _DetailAlbedoMap; an empty _MainTex is white.
/// 37: Koikano/main_item_map parts are lit as Standard (the lighthouse's rocks).
/// 38-39: KKUTS and KKUSS character/item/alpha/hair/eye shaders, outlines, extra texture slots, ME copies, ShadowsOnly, and backed zipmod priority.
/// 40: coordinate-specific ABMX takes the open's outfit (abmx::for_outfit), not outfit 0; a garment prefab keeps
/// renderers whose meshes share a name and material (push_meshes keys by the mesh asset).
/// 42: an accessory id taken by number from a mod hangs on its list Parent; BetterPenetration body DynamicBones (cf_J_Vagina/cf_J_Belly) are held outside H scenes.
/// 43: a skinned part's bones follow its bind poses when the skeleton was another renderer's (rig::align_bones_to_bind_poses).
/// 44: a clothes mask (OverBodyMask/OverBraMask/OverInnerMask) is the texture of that exact name or none, as the game loads it.
/// 45: an opaque MaterialEditor normal map keeps its red as x (clothes_texture::convert_runtime_normal_map_rows).
/// 46: MaterialEditor normal maps are no longer sRGB-linearised (the shader reads the stored vector).
/// 47: a clothing slot without an archive keeps to its own category (select_card_clothes); a MaterialEditor switch to
/// xukmi/MainOpaquePlus with its own `_ReflectCol` marks the material (accessories::mark_main_opaque_plus).
/// 48: card MaterialEditor colours reach a clothes material switched to a Studio item shader (push.rs me_studio_item);
/// a mesh drawn from several garment-state GameObjects shows while any of them is active (clothes_state_filter).
/// 49: a KKUTS clothes part hands its `_ColorMask` to the renderer (SessionPart::from_mesh shader_textures).
/// 50: a top sub part id the lists lack falls back to the part's default id, then 0 (select_card_top_subparts).
/// 51: a material whose shader Material Editor swapped takes the new shader's state (shader_states::complete_swapped).
/// 52: a matcap normal landing stores raw bytes with `srgb=0, mip_policy=0`, like the body `_NormalMap` landing,
/// instead of gamma-encoding them and flagging the slot sRGB (clothes_texture::normal_map_stored_png_from and
/// mark_native_runtime_normal_texture). MaterialEditor hands both properties the same `Texture` instance (its cache
/// is CRC64-of-bytes keyed), and Unity's sampling settings live on the texture, so the original cannot treat the two
/// landings differently; 11-29's reading (item 46) fixes which side is right. Measured **not** to be the mottle's
/// cause (B line poisoned ForMatCap mip >=1 with three positive controls; the mottled region stayed inside the noise
/// floor), so this closes a read divergence, not a visible symptom.
/// 53: a catalogue texture lookup takes the card's own KKEx resolve before the flat (cat, id) pair
/// (catalog_textures::catalog_texture_rows). Sideloader writes the assigned id into the card field and keeps
/// (ModID, Slot, LocalSlot) beside it, so an id only a zipmod's own list answers -- cat 420 id 400, cat 410
/// id 1773 -- used to come back empty: the three lookups in that file consulted neither. Measured over the 12
/// KK cards, 27 (card, category) pairs carried the resolve and missed (420 on 7 cards, 410 and 411 on 10 each),
/// while the categories that already went through face_detail_entry_for_property missed on none.
/// 54: the body's `_NormalMapDetail` takes the card's own MaterialEditor override (extract.rs, the ME body block),
/// with the **override's** conversion -- `convert_runtime_normal_map_me_override(png, body_normal_flip_rows(true))`,
/// the branch `start_normal_job` already takes for a MaterialEditor `_NormalMap`, not the bundle converter. The slot
/// list beside it has four entries and this was not one of them, so a card's own detail normal for the body was read
/// by nothing: measured on 9 of the 12 KK cards (c01-c06, c10-c12), and on six of those the catalogue path gave no
/// detail normal at all. `OK_NO_ME_BODY_NORMAL_DETAIL=1` restores the previous behaviour (measured 9/12 -> 0/12, with
/// the catalogue path's 4/12 unchanged in both arms, and c07/c08/c09 unchanged).
/// 55: a card that names `Default.Body.Female` or `Default.Body.Male` gets that GUID's own base body, not the
/// configured one (mods::default_body_source). Both are registered bodies with `AllowRandom = false`
/// (`UncensorSelector.cs:1911`/`:1914`, KK) whose asset, colour mask and material follow the **GUID's** sex
/// (`:1013-1025`); the saved GUID is dropped on a sex mismatch only when not Genderbender and not in Studio
/// (`:157`). Treating them as "no choice" sent c12 -- a male card naming `Default.Body.Female` -- through the
/// configuration's `Random`, which resolves to nothing for a male card here, and then to the stock male body:
/// `o_body_a` 6823 vertices where KK draws 8302, so the body came through the front of its clothes. Measured over
/// the twelve: c12 6823 -> 8302, the other eleven identical.
/// 56: a catalogue texture id whose named archive is **not installed** comes off, as the original takes it off, instead
/// of falling through to the same-numbered vanilla row (`catalog_textures::catalog_texture_rows`, the `None` arm, using
/// `face_texture::absent_mod_takes_the_id_off` -- `UniversalAutoResolver.cs:1057`/`:1040`/`:1045`, KK). The answer
/// travels in the card (`ResolvedRow::TakenOff`) so an OK card draws it off as well; a card converted before this
/// question existed has no answer and keeps today's behaviour.
///
/// **What it changes is not measured in the configuration that matters.** Over the twelve KK cards opened with the
/// installation alone: 63 absent-archive resolves, every one taken off, and 2 with a same-numbered row to take off
/// (c06 cat 424 id 12, c11 cat 424 id 3, both naming `cbr95810_ph`; `underhair` 234787 -> 0 and 35722 -> 0). But a
/// conversion resolves that same GUID -- to `base_v1/mods/.../[cbr95810] pubic hair v1.0.zipmod`, row 12 `uh12` --
/// and `cbr95810_ph` is in the library's `mods_index.db`, which is what answers GUIDs when the library is mounted
/// (`mods::find_guids_inner`, the `modsindex::serves` branch). So in the reader those two are **not** examples of
/// this rule, and which ids it reaches there is unmeasured: only one whose archive is in neither the installation
/// nor the library index (2026-12-05).
/// 57: the body's MaterialEditor `DetailMask` keeps a record that says sRGB (extract::apply_me_body_detail_mask, the
/// same `mark_material_editor_texture` the head's ME masks take). The record used to be removed, and a slot with no
/// record takes the UE call site's linear default: the shader read the card's mask undecoded where the original's
/// MaterialEditor texture is sRGB (c06: stored bytes identical to the reference's, seen values G/B 32/26 of 255 apart).
/// 9 of the 12 KK reference cards hold this override (c01-c06, c09-c11). The body's ME `linemask`/`alphamask` take the
/// same branch shape and are not part of this (2026-12-08).
/// 58: the body's MaterialEditor shader switch also writes the shader's MaterialEditor XML `DefaultValue`s (Float and
/// Color) after the card's draw settings and before its ME floats and colours, as KK `MaterialAPI.SetShader` does
/// (accessories::apply_me_body_xml_defaults). KKUTS bodies gain about 93 values; c12 `_SpecularPower` -1 -> 0 (the
/// reference reads 0), c01 `_rimV`/`_rimpower` 0.4/0.1 -> 0/0. On screen the body moves by one of them,
/// `_2nd_ShadeColor` 0.6 -> 0.75 (ledger 264-10). Only the body; the face's switch is logged and left as it was. An OK
/// card carries the answer as `me-shader-defaults`, optional (2026-12-08).
/// 59: the face's MaterialEditor shader switch takes the same XML defaults (the 58 hold-back is gone, ledger 264-20):
/// on the KKUTS face `_1st_ShadeColor` 0.75 -> 0.85 among them, lightening the face's shade on 7 cards (2026-12-08).
/// 60: the face's main mesh `_NormalMap` carries an explicit runtime record `[1,w,w,1,1]` (extract::mark_face_normal_srgb,
/// the head family's): it had no normal landing and sampled the author's sRGB bytes raw (y +0.46 on a flat normal,
/// ledger 264-25/27). Bytes unchanged; only the record is new (2026-12-08).
/// 61: a head pinned to a mod with no list row falls back to vanilla row 0 like the original (face_texture::
/// resolve_face_entry), so the face is composed with that row's colour mask and both skin colours instead of the skin
/// colour alone (ledger 264-29/30). Only cards whose head mod was absent change; 0 of the 101 crowd OK cards do
/// (their head row always resolves, so the fallback never runs there). Who it protects: OK cards converted from KK
/// cards whose head mod was absent at conversion -- a family that does not exist today; unmeasured, bounded
/// (2026-12-08).
/// 62: the body's MaterialEditor `_NormalMapDetail` is stored gamma-encoded with an explicit `[1,w,w,1,1]` record
/// (clothes_texture::body_me_detail_normal_stored_png, the head family's form). It was linear bytes in a slot sampled
/// as sRGB: a flat detail normal reached the shader as y −0.57 and tilted every such body's base-shade normal (ledger
/// 264-87/88; c01/c03 D1 −37.7/−21.5 came from it). Only bodies holding this ME override change (2026-12-09).
/// 63: the same encode now also covers the catalogue's (cat 420) bundle detail normal, and both are encoded only under
/// the KKUTS/KKUSS condition that writes the record (clothes_texture::body_detail_normal_for_srgb_slot). The bundle's
/// raw bytes sat in that sRGB slot too: c09 shader-seen y −0.553, D1 −27.9 (ledger 264-90). Changes KKUTS/KKUSS bodies
/// with a catalogue detail normal; a non-KKUTS body's ME detail goes back to its unencoded (never sampled) form.
/// 64: outside Studio a male card keeps his son (`card::son_is_drawn`: the second gate is `DisplayPenis` there, not
/// false); a Studio add is its own entry (the key hashes the gate). Changes male cards opened outside Studio (2026-12-16).
const SESSION_CACHE_REVISION: u32 = 64;
/// What the library contributes to an open, by content (not file times): the same library in another clone, after a
/// git checkout or a copy gives the same identity, so its cached opens stay valid there. Memoized per process.
fn library_identity(lib: &Path) -> String {
    use sha2::Digest;
    static MEMO: std::sync::OnceLock<std::sync::Mutex<HashMap<(PathBuf, Vec<(u64, Option<std::time::SystemTime>)>), String>>> = std::sync::OnceLock::new();
    const FILES: [&str; 4] = ["oklib.json", "sources.okidx", "converted.tsv", "edits.stamp"];
    // Cheap stamp to notice changes inside this process; the identity itself is content-based.
    let stamp: Vec<_> = FILES.iter().map(|f| std::fs::metadata(lib.join(f)).map(|m| (m.len(), m.modified().ok())).unwrap_or((0, None))).collect();
    let memo_key = (lib.to_path_buf(), stamp);
    let memo = MEMO.get_or_init(Default::default);
    if let Some(v) = memo.lock().unwrap().get(&memo_key) { return v.clone(); }
    let mut h = sha2::Sha256::new();
    for f in FILES {
        if f == "edits.stamp" { continue; }
        let p = lib.join(f);
        let Ok(mut file) = std::fs::File::open(&p) else { h.update(b"-"); continue; };
        h.update(f.as_bytes());
        use std::io::{Read, Seek, SeekFrom};
        if f == "sources.okidx" {
            // Binary index (rewritten whole when it changes): size plus first and last MiB.
            const SPAN: u64 = 1 << 20;
            let len = file.metadata().map(|m| m.len()).unwrap_or(0);
            h.update(len.to_le_bytes());
            let mut buf = vec![0u8; SPAN.min(len) as usize];
            if file.read_exact(&mut buf).is_ok() { h.update(&buf); }
            if len > SPAN && file.seek(SeekFrom::End(-(SPAN as i64))).is_ok() && file.read_exact(&mut buf).is_ok() { h.update(&buf); }
        } else {
            // Text: git may check it out with CRLF in one clone and LF in another.
            let mut buf = Vec::new();
            let _ = file.read_to_end(&mut buf);
            buf.retain(|&b| b != b'\r');
            h.update(&buf);
        }
    }
    // Model edits (<id>.okedit.json beside the models): their contents, not the time edits.stamp was written.
    let mut edits: Vec<PathBuf> = Vec::new();
    for dir in std::fs::read_dir(lib.join("models")).into_iter().flatten().flatten() {
        for e in std::fs::read_dir(dir.path()).into_iter().flatten().flatten() {
            if e.file_name().to_string_lossy().ends_with(".okedit.json") { edits.push(e.path()); }
        }
    }
    edits.sort();
    for e in &edits {
        h.update(e.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default().as_bytes());
        let mut text = std::fs::read(e).unwrap_or_default();
        text.retain(|&b| b != b'\r');
        h.update(&text);
    }
    let id = hex(&h.finalize()[..16]);
    memo.lock().unwrap().insert(memo_key, id.clone());
    id
}
pub fn session_cache_key(lib: &Path, card: &Path, outfit: i32) -> Option<String> {
    use sha2::Digest;
    let bytes = std::fs::read(card).ok()?;
    let mut h = sha2::Sha256::new();
    // okopen3: bumped once for the face _AlphaMask (masked face); later output changes bump SESSION_CACHE_REVISION.
    h.update(b"okopen3");
    // Without baked opens (okBk): a baked card names the same entries as the plain card.
    h.update(&*crate::cardbake::strip(&bytes));
    h.update(outfit.to_le_bytes());
    // The effective clothes states: the reader passes them explicitly (all worn = zeros), a warm process does not;
    // both must name the same entry. All worn hashes as nothing, the key entries were first stored under.
    let states = crate::unity::requested_clothes_states();
    h.update(if states == [0u8; 9] { Vec::new() } else { states.to_vec() });
    if crate::unity::all_clothes_states() { h.update(b"allstates"); }
    match card_models(&bytes) {
        // An OK card names every library model it uses (okLb): only those matter, so the library growing (new models,
        // a longer index) keeps its cached opens. A model changes by being rebuilt (size) or edited (.okedit.json).
        Some(models) => for id in models {
            let dir = lib.join("models").join(id.get(..2).unwrap_or("__"));
            h.update(id.as_bytes());
            h.update(std::fs::metadata(dir.join(format!("{id}.okmodel"))).map(|m| m.len()).unwrap_or(0).to_le_bytes());
            let mut edit = std::fs::read(dir.join(format!("{id}.okedit.json"))).unwrap_or_default();
            edit.retain(|&b| b != b'\r');
            h.update(&edit);
        },
        // An original card resolves through the whole library.
        None => h.update(library_identity(lib).as_bytes()),
    }
    h.update(env!("CARGO_PKG_VERSION").as_bytes());
    h.update(SESSION_CACHE_REVISION.to_le_bytes());
    // The extractor's own source (build.rs): the cache is shared by every checkout and build on this machine (C and E,
    // the reader, the street, packaged stages), so an entry stored by other code is never reused, revision bump or not.
    h.update(env!("OK_EXTRACT_SOURCE_HASH").as_bytes());
    // The son gate (a Studio add has none, `card::son_is_drawn`) changes what the open holds; the default (drawn)
    // hashes as nothing.
    if !crate::card::son_is_drawn() { h.update(b"son-gate-closed"); }
    // An OK Studio character state is another entry; without one the key stays as before.
    if let Some(status) = crate::studio_status::cache_key_bytes() { h.update(b"studio-status"); h.update(&status); }
    // The mods enabled in this process and their versions (okmods.rs); with none the key stays as before.
    if let Some(mods) = crate::okmods::cache_key_bytes() { h.update(b"mods"); h.update(&mods); }
    // Raw texture containers (OK_RAW_TEXTURES=1) are a different entry from the PNG one.
    if crate::teximg::raw_enabled() { h.update(b"raw-textures"); }
    // A GPU-skinned open (the live reader) is another entry, and so is its head with OK_HEAD_GPUSKIN: without it the
    // head is baked static (kind 0) and ABMX head bones / face sliders never reach the face. Without OK_GPU_SKIN the
    // key stays as before.
    if crate::profile::var("OK_GPU_SKIN").ok().as_deref() == Some("1") {
        h.update(b"gpu-skin");
        if crate::profile::var("OK_HEAD_GPUSKIN").is_ok() { h.update(b"head-skin"); }
    }
    // The installed zipmods (fallback) are not part of the key: an OK card that carries its own pack never reads them.
    // An open that did read them stores their identity in the entry, and the entry only counts while they are unchanged.
    Some(hex(&h.finalize()[..16]))
}
const ENTRY_MAGIC: &[u8; 4] = b"OKC2";
/// An entry for this key exists in the open cache.
pub fn session_cache_has(key: &str) -> bool {
    session_cache_dir().is_some_and(|d| d.join(format!("{key}.okpreview")).is_file())
}
/// Cached open for this key, if it is still valid: an entry that used the zipmod fallback must find it unchanged.
pub fn session_cache_load(key: &str) -> Option<Vec<u8>> {
    let path = session_cache_dir()?.join(format!("{key}.okpreview"));
    let bytes = std::fs::read(&path).ok()?;
    if bytes.len() < 8 || &bytes[..4] != ENTRY_MAGIC { return None; }
    let n = u32::from_le_bytes(bytes[4..8].try_into().ok()?) as usize;
    let inputs = std::str::from_utf8(bytes.get(8..8 + n)?).ok()?;
    // What the open read besides the card and the library (see session_cache_store_in): both must be the same now.
    // An entry without the configuration identity is from before it was stored and is rebuilt.
    let (fallback, config) = inputs.split_once(ENTRY_INPUT_SEPARATOR)?;
    if !fallback.is_empty() && fallback != crate::gamefs::fallback_identity() { return None; }
    if config != open_config_identity() {
        eprintln!("ok-extract: open cache {key} was built with another UncensorSelector or KKS_Colliders configuration ({config}); rebuilding");
        return None;
    }
    let out = lz4_flex::block::decompress_size_prepended(&bytes[8 + n..]).ok()?;
    // Least recently used goes first when the cache is trimmed: a hit counts as a use.
    if let Ok(f) = std::fs::File::options().write(true).open(&path) { let _ = f.set_modified(std::time::SystemTime::now()); }
    Some(out)
}
/// `fallback`: gamefs::fallback_identity() when the open read installed zipmods, else empty.
pub fn session_cache_store(key: &str, preview: &[u8], fallback: &str) {
    let Some(dir) = session_cache_dir() else { return; };
    session_cache_store_in(&dir, key, preview, fallback);
}
/// Store a verified open in the game's cache (acceptance runs with OK_NOCACHE, the game does not).
pub fn session_cache_warm(key: &str, preview: &[u8], fallback: &str) {
    if let Some(dir) = session_cache_location() { session_cache_store_in(&dir, key, preview, fallback); }
}
/// Cache budget: OK_LIBRARY_CACHE_GB (default 64). An open is ~60 MB, so 4 GB held fewer outfits than one card set.
fn session_cache_budget() -> u64 {
    let gb = std::env::var("OK_LIBRARY_CACHE_GB").ok().and_then(|v| v.parse::<u64>().ok()).filter(|v| *v > 0).unwrap_or(64);
    gb << 30
}
/// Separates the inputs an entry records: the zipmod fallback identity, then the UncensorSelector configuration.
const ENTRY_INPUT_SEPARATOR: char = '\u{1f}';
/// What an entry records besides the card and the library (session_cache_store_in), read now: on the opening thread,
/// whose card pack may hold the UncensorSelector configuration.
thread_local! { static DEFER_STORE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// Opens on this thread store their open-cache entry on another thread (the game: the process outlives it, and the
/// girl is shown without waiting for the entry to be written). Command-line tools store it before they return.
pub struct DeferCacheStore(bool);
impl DeferCacheStore { pub fn begin() -> Self { Self(DEFER_STORE.with(|d| d.replace(true))) } }
impl Drop for DeferCacheStore { fn drop(&mut self) { DEFER_STORE.with(|d| d.set(self.0)); } }
pub fn defer_cache_store() -> bool { DEFER_STORE.with(|d| d.get()) }
pub fn session_cache_inputs(fallback: &str) -> String { format!("{fallback}{ENTRY_INPUT_SEPARATOR}{}", open_config_identity()) }
/// The configurations an open read without an installation: UncensorSelector (the body) and KKS_Colliders (skirt and
/// breast colliders). An entry built with others is rebuilt.
fn open_config_identity() -> String { format!("{}|{}", crate::mods::uncensor_config_identity(), crate::dbone::game_colliders::Settings::library_identity()) }
/// session_cache_store with the inputs read on the opening thread (a store finished on another thread).
pub fn session_cache_store_prepared(key: &str, preview: &[u8], inputs: &str) {
    let Some(dir) = session_cache_dir() else { return; };
    session_cache_write(&dir, key, preview, inputs);
}
fn session_cache_store_in(dir: &Path, key: &str, preview: &[u8], fallback: &str) { session_cache_write(dir, key, preview, &session_cache_inputs(fallback)); }
fn session_cache_write(dir: &Path, key: &str, preview: &[u8], inputs: &str) {
    let dir = dir.to_owned();
    if std::fs::create_dir_all(&dir).is_err() { return; }
    // (stores of one process may run at once: deferred ones on their own threads)
    static WRITES: AtomicU64 = AtomicU64::new(0);
    let tmp = dir.join(format!("{key}.{}.{}.tmp", std::process::id(), WRITES.fetch_add(1, Ordering::Relaxed)));
    // The configuration decides the body when the card names none (a packaged game that did not find it stored the
    // censored base body here, and every reader, C and E alike, drew that). The key is only the card and the library.
    let mut data = Vec::with_capacity(preview.len() / 2);
    data.extend_from_slice(ENTRY_MAGIC);
    data.extend_from_slice(&(inputs.len() as u32).to_le_bytes());
    data.extend_from_slice(inputs.as_bytes());
    data.extend_from_slice(&lz4_flex::block::compress_prepend_size(preview));
    if std::fs::write(&tmp, &data).is_ok() {
        if std::fs::rename(&tmp, dir.join(format!("{key}.okpreview"))).is_err() { let _ = std::fs::remove_file(&tmp); }
    }
    // Bounded: drop the least recently used entries beyond the budget.
    let mut files: Vec<_> = std::fs::read_dir(&dir).into_iter().flatten().flatten()
        .filter_map(|e| { let m = e.metadata().ok()?; Some((m.modified().ok()?, m.len(), e.path())) }).collect();
    files.sort();
    let budget = session_cache_budget();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    for (_, len, path) in files { if total <= budget { break; } if std::fs::remove_file(&path).is_ok() { total -= len; } }
}

/// The card names OK base library models (`okLb`, written by `--oklib card`).
pub fn is_library_card(card: &Path) -> bool {
    // The chunk heads alone: a card with its pack is tens of MB, and every open asks this several times.
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut file) = std::fs::File::open(card) else { return false; };
    let size = file.metadata().map_or(0, |m| m.len());
    let mut head = [0u8; 8];
    if file.read_exact(&mut head).is_err() || &head != b"\x89PNG\r\n\x1a\n" { return false; }
    let mut pos = 8u64;
    while pos + 12 <= size {
        if file.seek(SeekFrom::Start(pos)).is_err() || file.read_exact(&mut head).is_err() { return false; }
        if &head[4..] == CARD_CHUNK { return true; }
        if &head[4..] == b"IEND" { return false; }
        pos += 12 + u64::from(u32::from_be_bytes(head[..4].try_into().unwrap()));
    }
    false
}

/// Whether a PNG card carries a chunk of this type before IEND.
pub fn png_has_chunk(bytes: &[u8], kind: &[u8; 4]) -> bool {
    if bytes.len() < 8 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" { return false; }
    let mut pos = 8usize;
    while pos + 12 <= bytes.len() {
        let len = u32::from_be_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
        let k = &bytes[pos + 4..pos + 8];
        if k == kind { return true; }
        if k == b"IEND" { return false; }
        pos = pos.saturating_add(12 + len);
    }
    false
}

/// The card without OK chunks (`okLb`, `okLc`, `okLt`, `okId`, `okTm`) and a legacy `okPv` snapshot: the original
/// KKS card data.
pub fn strip_ok_chunks(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() < 8 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" { return Err("not a PNG card".into()); }
    let mut out = bytes[..8].to_vec();
    let mut pos = 8usize;
    while pos + 12 <= bytes.len() {
        let len = u32::from_be_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
        let end = pos.checked_add(12 + len).filter(|e| *e <= bytes.len()).ok_or("truncated PNG chunk")?;
        let kind = &bytes[pos + 4..pos + 8];
        if kind == b"IEND" { out.extend_from_slice(&bytes[pos..]); return Ok(out); }
        if kind != CARD_CHUNK && kind != PACK_CHUNK && kind != crate::tree_answers::CHUNK && kind != IDENTITY_CHUNK
            && kind != TRIM_CHUNK && kind != b"okPv" { out.extend_from_slice(&bytes[pos..end]); }
        pos = end;
    }
    Err("missing PNG IEND".into())
}

/// The settings a working card was opened with before it was one (`working_card`), JSON: logical key -> contents.
pub const SETTINGS_CHUNK: &[u8; 4] = b"okSt";
/// A card's pack told from another's without reading it: its length and the chunk's checksum.
type PackMark = Option<(usize, [u8; 4])>;
fn pack_mark(card: &[u8]) -> PackMark {
    let pack = png_chunk(card, PACK_CHUNK)?;
    let end = pack.as_ptr() as usize - card.as_ptr() as usize + pack.len();
    Some((pack.len(), card.get(end..end + 4)?.try_into().ok()?))
}
/// The settings each pack read lately holds: an edit asks at every step, and decoding 60 MB for a few hundred bytes takes
/// longer than the edit.
static PACK_SETTINGS: Mutex<Vec<(PackMark, crate::gamefs::CardSettings)>> = Mutex::new(Vec::new());
fn remember_settings(id: PackMark, settings: crate::gamefs::CardSettings) {
    let mut held = PACK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner());
    held.retain(|(i, _)| *i != id);
    if held.len() >= 16 { held.remove(0); }
    held.push((id, settings));
}
fn pack_settings(card: &[u8]) -> Result<crate::gamefs::CardSettings, String> {
    let Some(pack) = png_chunk(card, PACK_CHUNK) else { return Ok(Default::default()) };
    let id = pack_mark(card);
    if let Some((_, s)) = PACK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(i, _)| *i == id) { return Ok(s.clone()); }
    let raw = crate::unity::SourceBytes::from(decode_card_pack_bytes(pack)?);
    let read: CardPackRef = bincode::deserialize(&raw).map_err(|e| format!("card pack: {e}"))?;
    let settings = crate::gamefs::settings_of(&crate::gamefs::pack_index(read.index, &raw));
    remember_settings(id, settings.clone());
    Ok(settings)
}
/// The card an edit works on: the original card data an OK card carries, and with it the settings the OK card opens with, so
/// that editing her changes what was edited and nothing else. It opens beside an installation as an original card does, and
/// followed that one's settings instead: C012's iris was 1024 wide before any edit and 512 after one (2026-12-23). What she
/// has no record of is not in the chunk, and is answered as it is for her. A card that is not an OK card comes back as it is.
pub fn working_card(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let plain = strip_ok_chunks(bytes)?;
    if png_chunk(bytes, CARD_CHUNK).is_none() { return Ok(plain); }
    let settings = pack_settings(bytes)?;
    let said: BTreeMap<&str, std::borrow::Cow<str>> = settings.iter().map(|(k, v)| (k.as_str(), String::from_utf8_lossy(v))).collect();
    crate::cardbake::with_chunk(&plain, SETTINGS_CHUNK, &serde_json::to_vec(&said).map_err(|e| e.to_string())?)
}
fn card_settings_of(card: &Path) -> Option<crate::gamefs::CardSettings> {
    #[cfg(test)]
    if std::env::var_os("OK_TEST_NO_SETTINGS").is_some() { return None; }
    let bytes = std::fs::read(card).ok()?;
    if png_has_chunk(&bytes, CARD_CHUNK) { return None; }
    let said: BTreeMap<String, String> = serde_json::from_slice(png_chunk(&bytes, SETTINGS_CHUNK)?).ok()?;
    Some(said.into_iter().map(|(k, v)| (k, v.into_bytes())).collect())
}

/// An OK card made from any card: an original KKS card, an OK card whose card data was edited (appearance, clothes,
/// parameters), or a legacy okPv card. OK chunks are dropped and the remaining original card data is converted again
/// from the base library, the card's zipmods and the zipmods the game uses for it (`make_ok_card`), so the models
/// list, digest and pack always match the card data.
pub fn remake_ok_card(lib: &Path, game: &Path, card: &Path) -> Result<(String, usize, Vec<u8>, usize), String> {
    // An OK card whose card data was edited still carries its pack and answers (the reader's save keeps the `ok*`
    // chunks): when they still cover every outfit it is kept as it is, with its digest and models made again. Made
    // from the zipmods only otherwise: a player without the card's third-party zipmods could not save an edited OK
    // card at all (tester's alice, 2026-11-16: 30 things lacking).
    // A bred child that depends on her parents is kept dependent, and that is decided here rather than left to
    // whether she happens to carry answers of her own: she opens through her parents' cards, so her own file holds
    // only what they do not. Before this, such a card went to `refresh_edited_ok_card`, which declines a card with no
    // `okLt` of its own (a child whose answers her parents already cover), and the card-data remake below would then
    // seal everything it read into her -- an 11 MB child silently becoming a 36 MB card that no longer needs anyone,
    // which the user never asked for and could not see (2026-11-28).
    if crate::breed::is_dependent(&std::fs::read(card).map_err(|e| format!("{}: {e}", card.display()))?) {
        return refresh_dependent_child(lib, card);
    }
    let refreshed = match refresh_edited_ok_card(lib, card) {
        Ok(Some(made)) => return Ok(made),
        Ok(None) => None,
        Err(e) => Some(e),
    };
    // A card that opened from itself until the open started asking something new (body paint, 525bc2e1a) is topped up
    // with the new answers only; made again from its card data only when that cannot be done -- and the log says why.
    if let Some(why) = &refreshed {
        match top_up_ok_card(lib, game, card) {
            Ok(made) => return Ok(made),
            Err(e) => {
                let line = format!("ok-extract: {}: could not top up the OK card ({e}) after its own open failed ({}); \
                    making it again from its card data", card.display(), why.lines().next().unwrap_or(why));
                eprintln!("{line}");
                crate::ffi::ffi_log(2, &line);
            }
        }
    }
    remake_from_card_data(lib, game, card).map_err(|e| match refreshed {
        Some(own) => format!("{e} (with its own pack and answers: {own})"),
        None => e,
    })
}

/// **An OK card topped up with what it never recorded**, everything it already carries left as it is.
///
/// The open keeps learning to draw more (body paint, 2026-12-21, `525bc2e1a`), and every such step asks a question no
/// card made before it recorded: the card's own open then fails strictly (the reader still shows her, without that
/// part). `refresh_edited_ok_card` fails on it and the old way out was to make the whole card again from its card
/// data and this machine's mods -- every answer and every recorded byte re-made, so anything this machine's mods do
/// differently changes her, and a mod no longer here takes parts away. Here the card is converted once more only to
/// **have** the new answers, and only what the card lacks is taken from that: answers it has no answer for
/// (`tree_answers::merge`, its own win) and pack entries, files and records it does not hold (`merge_card_pack`, its
/// own win). Every other chunk -- `okId`, the voice, the nickname, the character data, `okAb`, `okMx` -- is the old
/// card's byte for byte. The result must open strictly **in a process of its own** (a check in this process could be
/// answered by what the conversion left in memory, see `seal_card`), and its `okLb` is then written as a refresh writes
/// it (`refresh_edited_ok_card`, with its "no parts lost" gate). Any failure is returned: the caller makes it again.
fn top_up_ok_card(lib: &Path, game: &Path, card: &Path) -> Result<(String, usize, Vec<u8>, usize), String> {
    let old = std::fs::read(card).map_err(|e| format!("{}: {e}", card.display()))?;
    if png_chunk(&old, CARD_CHUNK).is_none() || png_chunk(&old, crate::tree_answers::CHUNK).is_none() {
        return Err("not an OK card carrying its own answers".into());
    }
    let source = card_as_made(card)?;
    let (_, _, fresh, _) = make_ok_card(lib, game, source.as_ref().map_or(card, |t| &t.0))
        .map_err(|e| format!("converting it again for the missing answers: {e}"))?;
    let mut merged = old.clone();
    if let Some(answers) = png_chunk(&fresh, crate::tree_answers::CHUNK) { merged = crate::tree_answers::merge(&merged, answers)?; }
    if let Some(pack) = png_chunk(&fresh, PACK_CHUNK) { merged = merge_card_pack(&merged, pack)?; }
    let work = lib.join("work");
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    static N: AtomicU64 = AtomicU64::new(0);
    let topped = TempCard(work.join(format!("topup_{}_{}.png", std::process::id(), N.fetch_add(1, Ordering::Relaxed))));
    std::fs::write(&topped.0, &merged).map_err(|e| format!("{}: {e}", topped.0.display()))?;
    let exe = ok_extract_exe(lib)?;
    let mut command = std::process::Command::new(&exe);
    #[cfg(windows)] { use std::os::windows::process::CommandExt; command.creation_flags(0x0800_0000); }
    let out = command.arg("X:/NoGame").arg("--oklib").arg("strict-check").arg(lib).arg(&topped.0)
        .stderr(std::process::Stdio::null()).output().map_err(|e| format!("{}: {e}", exe.display()))?;
    let text = String::from_utf8_lossy(&out.stdout);
    if !text.contains("OKSTRICT ok") {
        return Err(format!("the topped-up card does not open from itself: {}",
            text.lines().find(|l| l.starts_with("OKSTRICT")).unwrap_or("no result").chars().take(600).collect::<String>()));
    }
    let made = refresh_edited_ok_card(lib, &topped.0)?.ok_or("the topped-up card is not an OK card with answers")?;
    eprintln!("ok-extract: {}: topped up with what it never recorded (its own data and answers kept; digest {})", card.display(), made.0);
    Ok(made)
}

/// `remake_ok_card` for a bred child that depends on her parents (`okDn` with `depends`): she is opened **as she
/// opens** -- her own card merged with her parents' and theirs (`breed::with_parents`) -- and only her `okLb` (digest
/// and models) is written again. Her own pack and answers, and the record of who her parents are, stay exactly as they
/// were, so the saved card is still the small dependent one.
///
/// It never falls back to making a whole card. Carrying everything is a different card (and roughly three times the
/// size); the user asks for that with 匯出完整卡 / `--oklib breed-export`, and a save must not quietly do it instead.
/// So when the refreshed open cannot be done -- her parents' cards are not findable, or an edit needs something nobody
/// has -- this fails and says so.
fn refresh_dependent_child(lib: &Path, card: &Path) -> Result<(String, usize, Vec<u8>, usize), String> {
    let own = std::fs::read(card).map_err(|e| format!("{}: {e}", card.display()))?;
    let explain = |what: &str, e: String, whole: usize| {
        // One reason, not one per outfit and clothing state: `open_outfits` joins every variant's failure with " | ",
        // and the same "her parent is missing" then arrives forty times over in the one line the reader shows.
        let first = e.split(" | ").next().unwrap_or(&e).to_owned();
        let e = if first.len() < e.len() { format!("{first}（其餘服裝同一個原因）") } else { e };
        // The whole size is only known once the merge succeeded; when it did not, saying "0.0 MB" would be a lie.
        let sizes = if whole > 0 { format!("她自己只有父母沒有的部分：{:.1} MB，整包會是 {:.1} MB", own.len() as f64 / 1e6, whole as f64 / 1e6) }
            else { format!("她自己只有父母沒有的部分：{:.1} MB", own.len() as f64 / 1e6) };
        format!("{e}\n這張卡是配種出來的孩子，開卡要讀父母的卡（{sizes}）。\
{what}另存不會自動把她變成完整卡 —— 那是另一種卡，要的話用「匯出完整卡」（--oklib breed-export）明確做一張。")
    };
    let whole = crate::breed::merged_for_open(own.clone(), card)
        .map_err(|e| explain("把父母的卡放回去，或和她放在一起，就能照常另存。", e, 0))?;
    let _library = hold_library(lib)?;
    let store = active().ok_or("library not active")?;
    // Nothing an earlier open in this process kept may stand in for this card's reads (as make_ok_card).
    crate::unity::release_bundle_caches();
    crate::clear_entry_memo();
    store.forget_models();
    let t_refresh = std::time::Instant::now();
    open_outfits(lib, &whole, "refresh").map_err(|e| explain("", e, whole.len()))?;
    crate::profile_tick("refresh: every outfit opened", t_refresh);
    let touched: Vec<String> = store.touched().iter().map(id_hex).collect();
    let nocache = std::env::var_os("OK_NOCACHE");
    std::env::set_var("OK_NOCACHE", "1");
    let digest = session_hash_outfit(lib, card, 0);
    if nocache.is_none() { std::env::remove_var("OK_NOCACHE"); }
    let (digest, parts, _) = digest.map_err(|e| explain("", e, whole.len()))?;
    let made = ok_card_with_answers(&own, &touched, &digest, parts)?;
    let pack = png_chunk(&made, PACK_CHUNK).map_or(0, <[u8]>::len);
    eprintln!("ok-extract: {}: 保持依賴父母（她自己 {:.1} MB，整包會是 {:.1} MB；digest {digest}）",
        card.display(), made.len() as f64 / 1e6, whole.len() as f64 / 1e6);
    Ok((digest, parts, made, pack))
}

/// `remake_ok_card` for an OK card carrying its answers (`okLt`): every outfit opened strictly from its own data and
/// the shared resources, as a strict check does, then its `okLb` digest and models made again. None: not such a card.
fn refresh_edited_ok_card(lib: &Path, card: &Path) -> Result<Option<(String, usize, Vec<u8>, usize)>, String> {
    let bytes = std::fs::read(card).map_err(|e| format!("{}: {e}", card.display()))?;
    if png_chunk(&bytes, CARD_CHUNK).is_none() || png_chunk(&bytes, crate::tree_answers::CHUNK).is_none() || png_has_chunk(&bytes, b"okPv") {
        return Ok(None);
    }
    let _library = hold_library(lib)?;
    let store = active().ok_or("library not active")?;
    // Nothing an earlier open in this process kept may stand in for this card's reads (as make_ok_card).
    crate::unity::release_bundle_caches();
    crate::clear_entry_memo();
    store.forget_models();
    let t_refresh = std::time::Instant::now();
    open_outfits(lib, &bytes, "refresh")?;
    crate::profile_tick("refresh: every outfit opened", t_refresh);
    let t_digest = std::time::Instant::now();
    let touched: Vec<String> = store.touched().iter().map(id_hex).collect();
    let nocache = std::env::var_os("OK_NOCACHE");
    std::env::set_var("OK_NOCACHE", "1");
    let digest = session_hash_outfit(lib, card, 0);
    if nocache.is_none() { std::env::remove_var("OK_NOCACHE"); }
    let (digest, parts, _) = digest?;
    crate::profile_tick("refresh: models+digest (outfit 0)", t_digest);
    // The gate for an operation that claims to keep her appearance (2026-12-11, after a card opened `ok` with
    // five garment parts gone and nothing said so): this path rewrites the same character's same wardrobe, so
    // the parts a strict open assembles must not DECREASE. Equality is not the test -- an edit may add -- and a
    // card written before `parts` was recorded has no number to compare, which is why this says nothing instead
    // of failing.
    parts_not_lost("saving this card", card, &bytes, parts)?;
    let made = ok_card_with_answers(&bytes, &touched, &digest, parts)?;
    let pack = png_chunk(&made, PACK_CHUNK).map_or(0, <[u8]>::len);
    eprintln!("ok-extract: {}: edited OK card kept its own pack and answers (digest {digest})", card.display());
    Ok(Some((digest, parts, made, pack)))
}

/// The `okLb` of an edited OK card written again: the models it already named plus the ones this round's opens read
/// from the library, and the digest of a strict open of outfit 0. Shared by `refresh_edited_ok_card` (which opens the
/// card itself) and `okclothes::file::wear_into` (which takes both from the sealing step's report, so it opens nothing).
pub(crate) fn ok_card_with_answers(bytes: &[u8], touched: &[String], digest: &str, parts: usize) -> Result<Vec<u8>, String> {
    let mut models: Vec<String> = card_models(bytes).unwrap_or_default();
    models.extend(touched.iter().cloned());
    models.sort();
    models.dedup();
    // `parts` rides along with the digest (2026-12-11): how many parts a strict open of outfit 0 assembled.
    // It is what lets an operation that claims to keep her appearance check itself -- the count is computed at
    // seal time either way, and without it recorded nothing can compare "before" with "after" without a second
    // open. A card written before this carries no `parts`, which reads as "no such number" (never as zero), so
    // such a card simply has nothing to check against.
    let payload = serde_json::to_vec(&serde_json::json!({"format":"oklib-card","version":1,"digest":digest,"parts":parts,"models":models})).unwrap();
    // (its settings are in its pack now)
    crate::tree_answers::with_chunk(&without_chunk(bytes, SETTINGS_CHUNK), CARD_CHUNK, &payload)
}
fn without_chunk(card: &[u8], kind: &[u8; 4]) -> Vec<u8> {
    let Some(held) = png_chunk(card, kind) else { return card.to_vec() };
    let at = held.as_ptr() as usize - card.as_ptr() as usize;
    [&card[..at - 8], &card[at + held.len() + 4..]].concat()
}

/// `remake_ok_card` from the card data alone: OK chunks dropped, converted again from the zipmods.
pub(crate) fn remake_from_card_data(lib: &Path, game: &Path, card: &Path) -> Result<(String, usize, Vec<u8>, usize), String> {
    let source = card_as_made(card)?;
    let (digest, parts, bytes, pack) = make_ok_card(lib, game, source.as_ref().map_or(card, |t| &t.0))?;
    let input = std::fs::read(card).map_err(|e| e.to_string())?;
    // The same gate as in `refresh_edited_ok_card`, on the path that makes an OK card again from its card data
    // and this machine's mods: making it again on a machine that lacks a zipmod the card used drops the parts
    // that zipmod answered for (Docs/ERROR_LOG.md 2026-12-01 saw accessories go that way), and the card it
    // writes keeps the same okId -- so the loss lands on her, silently. A card whose `okLb` records no parts
    // (written before that number existed) has nothing to compare, and says nothing.
    parts_not_lost("making this card again", card, &input, parts)?;
    Ok((digest, parts, keep_identity(&input, bytes)?, pack))
}

/// Convert an explicitly selected outfit without renumbering coordinates or plugin references.
/// Studio's saved coordinate is authoritative; the single-character display heuristic is not.
pub fn remake_ok_card_for_outfit(lib: &Path, game: &Path, card: &Path, outfit: i32) -> Result<(String, usize, Vec<u8>, usize), String> {
    let bytes = std::fs::read(card).map_err(|e| e.to_string())?;
    let info = crate::card::parse_card_bytes_mode(&bytes, outfit, false)?;
    if outfit < 0 || outfit as usize >= info.coordinate_count {
        return Err(format!("outfit {outfit} outside {} saved coordinates", info.coordinate_count));
    }
    let source = card_as_made_with_policy(card, false)?;
    let (digest, parts, made, pack) = make_ok_card_for_outfit(lib, game, source.as_ref().map_or(card, |t| &t.0), outfit)?;
    Ok((digest, parts, keep_identity(&bytes, made)?, pack))
}

/// A temporary card next to the original, so zipmods kept in the card's folder are still the card's own; removed on drop.
struct TempCard(PathBuf);
/// `OK_KEEP_WORK=1`: the work cards of a sealing or conversion stay (the card a failing step was given is what the
/// failure must be reproduced from, and every step's input is a temporary file).
impl Drop for TempCard {
    fn drop(&mut self) {
        if std::env::var_os("OK_KEEP_WORK").is_some() { eprintln!("ok-extract: kept {}", self.0.display()); return; }
        let _ = std::fs::remove_file(&self.0);
    }
}

/// The card an OK card is made from: OK chunks stripped, and the outfit shown moved to outfit 0
/// (okclothes::shown_outfit_first). None when that is the card itself.
fn card_as_made(card: &Path) -> Result<Option<TempCard>, String> {
    card_as_made_with_policy(card, true)
}
fn card_as_made_with_policy(card: &Path, choose_display_outfit: bool) -> Result<Option<TempCard>, String> {
    let bytes = std::fs::read(card).map_err(|e| format!("{}: {e}", card.display()))?;
    let plain = working_card(&bytes)?;
    let shown = if choose_display_outfit {
        crate::okclothes::shown_outfit_first(&plain).map_err(|e| format!("{}: shown outfit: {e}", card.display()))?
    } else { None };
    if shown.is_none() && plain.len() == bytes.len() { return Ok(None); }
    if let Some((_, k)) = &shown { eprintln!("OKCARD {} shows outfit {k} as outfit 0", card.display()); }
    let temp = TempCard(card.with_file_name(format!(".okremake-{}-{}.png", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0))));
    std::fs::write(&temp.0, shown.map_or(plain, |s| s.0)).map_err(|e| format!("{}: {e}", temp.0.display()))?;
    Ok(Some(temp))
}

/// Game-mode digest of an original card as its OK card is made from it (card_as_made): what the OK card must give.
fn live_digest(game: &Path, card: &Path) -> Result<(String, usize, Vec<u8>), String> {
    let source = card_as_made(card)?;
    session_digest(game, source.as_ref().map_or(card, |t| &t.0))
}

/// A project card opened the way the game opens it (an OK card from the project's base library, a legacy okPv card
/// from its own snapshot, an original KKS card from the installed game). Tests and offline tools (animation sampling).
pub(crate) fn open_test_card(card: &Path, outfit: i32) -> Result<crate::session::OkSession, String> {
    if std::env::var_os("OK_BASE_LIBRARY").is_none() {
        std::env::set_var("OK_BASE_LIBRARY", Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/IndependentResources/base_v1"));
    }
    if crate::portable::png_snapshot(&std::fs::read(card).map_err(|e| e.to_string())?)?.1.is_some() { return crate::portable::load_outfit(card, outfit); }
    // Tests run beside each other: an original card's open (or a test standing in for one) puts a view of the mods up for
    // the whole process, and an OK card opening under it is refused the archives of its own pack -- her hair was gone and
    // the dye test red, once in many full runs (2026-12-23). So the two take turns here.
    #[cfg(test)]
    let _turn = (std::env::var_os("OK_TEST_NO_TURNS").is_none() && !holds_original_open() && !holds_library()
        && std::fs::read(card).is_ok_and(|b| png_has_chunk(&b, CARD_CHUNK))).then(lock_original_open);
    let mut session = crate::session::open(&root_for_card(Path::new(""), Some(card)), Some(card), outfit)?;
    // The game shapes a session after opening it (portable::load does so itself).
    if session.body_shaped.is_none() { let body = session.shape_body.clone(); let face = session.shape_face.clone(); session.apply_shape(&body, &face); }
    Ok(session)
}

/// The library model ids an OK card names in its `okLb` payload (None: not an OK card, or no model list).
pub fn card_models(bytes: &[u8]) -> Option<Vec<String>> {
    if bytes.len() < 8 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" { return None; }
    let mut pos = 8usize;
    while pos + 12 <= bytes.len() {
        let len = u32::from_be_bytes(bytes[pos..pos + 4].try_into().ok()?) as usize;
        let kind = &bytes[pos + 4..pos + 8];
        if kind == CARD_CHUNK {
            let payload: serde_json::Value = serde_json::from_slice(bytes.get(pos + 8..pos + 8 + len)?).ok()?;
            let mut ids: Vec<String> = payload["models"].as_array()?.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect();
            ids.sort();
            ids.dedup();
            return Some(ids);
        }
        if kind == b"IEND" { return None; }
        pos += 12 + len;
    }
    None
}

/// The session digest an OK card recorded when it was made (its `okLb` payload).
/// The preservation gate, said out loud in all three cases (2026-12-11, after the first version passed silently when
/// the card carried no recorded count): `parts` must not fall below what the card's `okLb` recorded. A card written
/// before that number existed has NO previous value, and this says so -- it must not read as "checked and fine",
/// because the oldest cards are exactly the ones most likely to have lost something. `what` names the operation.
pub(crate) fn parts_not_lost(what: &str, card: &Path, input: &[u8], parts: usize) -> Result<(), String> {
    let line = match library_card_parts(input) {
        None => format!("OKPARTS n/a\t{what}\t{}\tnow={parts}\tthis card records no part count (written before it was recorded), so this check does not apply", card.display()),
        Some(before) if parts < before => {
            let line = format!("OKPARTS lost\t{what}\t{}\trecorded={before}\tnow={parts}", card.display());
            eprintln!("{line}");
            crate::ffi::ffi_log(2, &line);
            return Err(format!("{}: {what} here would lose {} of its {before} parts (it assembles {parts} now) -- this machine does not have everything the card was made with. The card was left alone.",
                card.display(), before - parts));
        }
        Some(before) => format!("OKPARTS ok\t{what}\t{}\trecorded={before}\tnow={parts}", card.display()),
    };
    eprintln!("{line}");
    crate::ffi::ffi_log(1, &line);
    Ok(())
}

/// The parts an `okLb` recorded, when it has the number: a card written before `parts` was recorded has none,
/// and that is "no such number", never zero (an operation with nothing to compare against stays silent).
pub fn library_card_parts(bytes: &[u8]) -> Option<usize> {
    let payload: serde_json::Value = serde_json::from_slice(png_chunk(bytes, CARD_CHUNK)?).ok()?;
    payload["parts"].as_u64().map(|n| n as usize)
}

pub fn library_card_digest(card: &Path) -> Option<String> {
    let bytes = std::fs::read(card).ok()?;
    if bytes.len() < 8 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" { return None; }
    let mut pos = 8usize;
    while pos + 12 <= bytes.len() {
        let len = u32::from_be_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
        let kind = &bytes[pos + 4..pos + 8];
        if kind == CARD_CHUNK {
            let payload: serde_json::Value = serde_json::from_slice(bytes.get(pos + 8..pos + 8 + len)?).ok()?;
            return payload["digest"].as_str().map(str::to_owned);
        }
        if kind == b"IEND" { return None; }
        pos += 12 + len;
    }
    None
}

static ORIGINAL_OPEN: Mutex<()> = Mutex::new(());
/// How the last card opened through the library got its resources (diagnostics, UE log).
pub static LAST_OPEN: Mutex<String> = Mutex::new(String::new());
/// The last library session came from the open-card cache.
pub static LAST_FROM_CACHE: AtomicBool = AtomicBool::new(false);

/// The configured base library (`OK_BASE_LIBRARY`, a directory with `oklib.json`).
pub fn configured_library() -> Option<PathBuf> {
    std::env::var_os("OK_BASE_LIBRARY").map(PathBuf::from).filter(|l| l.join("oklib.json").is_file())
}

/// Which game an installation is: `"kk"` (its `Koikatu.exe`), `"kks"` (its `KoikatsuSunshine.exe`), or **None**
/// when it cannot be told -- a bare folder of zipmods named `mods`, a deliberately absent game (`X:/NoGame`), or a
/// base library standing in for one. None means "do not claim", not "Sunshine": claiming would refuse the
/// zipmods-beside-the-card mode, which has no installation at all.
pub fn installation_game(game: &Path) -> Option<&'static str> {
    if game.as_os_str().is_empty() { return None; }
    if game.join("KoikatsuSunshine.exe").is_file() { return Some("kks"); }
    if game.join("Koikatu.exe").is_file() { return Some("kk"); }
    None
}

/// Refuses a card that is not this installation's game, with the reason the reader shows. The two games' id lists
/// are different lists, so extracting a Koikatsu 1 card out of a Sunshine installation draws other items with the
/// same numbers -- `open_original_card` refuses it for the session path, and this is the same refusal for the
/// **static extraction** path (`extract_session`, which `OKExtractCard` calls). Both are needed: the reader falls
/// back to the static path when a session open fails, so the session refusal came out as 「已載入3D」 with a KK
/// card drawn out of Sunshine data (B 線 2026-12-04, `OKGalleryWidget.cpp` `FinishPreparedPreview`).
pub fn refuse_card_of_another_game(game: &Path, card: &Path) -> Result<(), String> {
    let Some(installed) = installation_game(game) else { return Ok(()) };
    let Ok(bytes) = std::fs::read(card) else { return Ok(()) };
    // Only a character card says which game it is; anything else is not this check's business.
    let Some(marker) = crate::card::card_marker(&bytes) else { return Ok(()) };
    let card_game = if marker.trim() == "【KoiKatuChara】" { "kk" } else { "kks" };
    if card_game == installed { return Ok(()); }
    let name = |g: &str| if g == "kk" { "Koikatsu 1" } else { "Koikatsu Sunshine" };
    Err(format!("{} is a {} card and {} is a {} installation. The two games' id lists are different lists, so \
        opening it from there would draw other items that happen to have the same numbers. Point 設定 › 遊戲目錄 \
        at a {} installation.", card.display(), name(card_game), game.display(), name(installed), name(card_game)))
}

#[cfg(test)]
mod foreign_card_tests {
    use super::*;
    fn install(dir: &Path, exe: &str) { std::fs::create_dir_all(dir).unwrap(); std::fs::write(dir.join(exe), b"x").unwrap(); }
    fn card(dir: &Path, name: &str, marker: &str) -> PathBuf {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"\x89PNG\r\n\x1a\n");
        bytes.extend_from_slice(&0u32.to_be_bytes());
        bytes.extend_from_slice(b"IEND");
        bytes.extend_from_slice(&0u32.to_be_bytes());
        bytes.extend_from_slice(&100i32.to_le_bytes());
        bytes.push(marker.len() as u8);
        bytes.extend_from_slice(marker.as_bytes());
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn the_static_extraction_refuses_the_other_games_card_and_nothing_else() {
        let root = std::env::temp_dir().join(format!("oklib_foreign_{}_{}", std::process::id(), line!()));
        let _ = std::fs::remove_dir_all(&root);
        let (kk, kks, nogame) = (root.join("kk"), root.join("kks"), root.join("mods"));
        install(&kk, "Koikatu.exe");
        install(&kks, "KoikatsuSunshine.exe");
        std::fs::create_dir_all(&nogame).unwrap();
        assert_eq!(installation_game(&kk), Some("kk"));
        assert_eq!(installation_game(&kks), Some("kks"));
        // Undeterminable stays undeterminable: a bare zipmod folder, a missing game, an empty path.
        assert_eq!(installation_game(&nogame), None);
        assert_eq!(installation_game(&root.join("not-here")), None);
        assert_eq!(installation_game(Path::new("")), None);

        let kk_card = card(&root, "kk.png", "【KoiKatuChara】");
        let kks_card = card(&root, "kks.png", "【KoiKatuCharaSun】");
        // The combination B 線 photographed: the user's own default game directory with a KK card.
        let refused = refuse_card_of_another_game(&kks, &kk_card).expect_err("a KK card must be refused there");
        assert!(refused.contains("Koikatsu 1") && refused.contains("遊戲目錄"), "{refused}");
        assert!(refuse_card_of_another_game(&kk, &kks_card).is_err(), "and the other way round");
        // The counter-cases, so the guard is not simply "refuse": each game's own card, and every case where the
        // installation or the file says nothing (the zipmods-beside-the-card mode has no installation at all).
        refuse_card_of_another_game(&kk, &kk_card).expect("a KK installation must open its own card");
        refuse_card_of_another_game(&kks, &kks_card).expect("a Sunshine installation must open its own card");
        refuse_card_of_another_game(&nogame, &kk_card).expect("no installation to compare against");
        refuse_card_of_another_game(&kks, &root.join("missing.png")).expect("a path that is not there is not this check's business");
        let not_a_card = root.join("plain.txt");
        std::fs::write(&not_a_card, b"not a png").unwrap();
        refuse_card_of_another_game(&kks, &not_a_card).expect("not a character card");
        let _ = std::fs::remove_dir_all(&root);
    }
}

/// Which game a library's vanilla data was converted from: `"kk"` (Koikatsu 1) or `"kks"` (Sunshine), as
/// `oklib.json`'s `game`. `convert` writes it; a library built before it existed has no field, so the answer is
/// None -- **undeterminable, never a guess**. A library's own version number does not say which game it holds.
pub fn library_game(lib: &Path) -> Option<String> {
    let text = std::fs::read_to_string(lib.join("oklib.json")).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    let game = value.get("game")?.as_str()?.trim().to_ascii_lowercase();
    (game == "kk" || game == "kks").then_some(game)
}

/// Record which game this library was converted from, so an open can tell a foreign card from one of its own
/// (`library_game`). Called by `convert`, which is the one place that knows the game.
pub fn note_library_game(lib: &Path, game: &Path) -> Result<(), String> {
    let marker = lib.join("oklib.json");
    let text = std::fs::read_to_string(&marker).map_err(|e| format!("{}: {e}", marker.display()))?;
    let mut value: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", marker.display()))?;
    let name = if crate::is_kk_installation(game) { "kk" } else { "kks" };
    value.as_object_mut().ok_or_else(|| format!("{} is not a JSON object", marker.display()))?
        .insert("game".to_owned(), serde_json::Value::String(name.to_owned()));
    std::fs::write(&marker, serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?)
        .map_err(|e| format!("{}: {e}", marker.display()))
}

/// A card whose game is not the library's game: the library holds one game's vanilla data, and the two games'
/// id lists are different lists, so answering a KK card from a Sunshine library is answering the wrong question.
///
/// A library built before `game` was written does not say which game it holds, and the check is deliberately
/// **asymmetric** there rather than refusing both ways: every library in use was converted from Sunshine, and
/// treating an unmarked one as foreign to Sunshine cards would send every ordinary open to the installation.
/// So an unmarked library answers Sunshine cards (status quo) and not Koikatsu 1 cards (the mismatch B 線
/// photographed). Re-running `convert` stamps the field and makes it exact in both directions.
/// The base library for a card's own game, when this machine has one: `OK_BASE_LIBRARY_KK` / `OK_BASE_LIBRARY_KKS`
/// if set and right, else a folder beside the library in use whose `oklib.json` names that game (the Koikatsu 1 one
/// is built as `base_kk1`). Listing one directory, no file read beyond those markers.
///
/// This is what lets a KK1 card open on a machine with no KK1 installation: its vanilla data is in a library here,
/// so there is nothing to refuse (2026-12-17; before that the open stopped and told the player to point 遊戲目錄 at
/// a Koikatsu 1 installation they may not have).
fn library_for_card_game(lib: &Path, want: &str) -> Option<PathBuf> {
    let env = if want == "kk" { "OK_BASE_LIBRARY_KK" } else { "OK_BASE_LIBRARY_KKS" };
    if let Some(named) = std::env::var_os(env).map(PathBuf::from) {
        if library_game(&named).as_deref() == Some(want) { return Some(named); }
    }
    if library_game(lib).as_deref() == Some(want) { return Some(lib.to_owned()); }
    let mut siblings: Vec<PathBuf> = std::fs::read_dir(lib.parent()?).ok()?.flatten().map(|e| e.path())
        .filter(|p| p.is_dir() && p != lib).collect();
    siblings.sort();
    siblings.into_iter().find(|p| library_game(p).as_deref() == Some(want))
}

fn card_is_foreign_to_library(bytes: &[u8], lib: &Path) -> bool {
    let card = if crate::card::card_is_kk(bytes) { "kk" } else { "kks" };
    match library_game(lib) {
        Some(game) => game != card,
        None => card == "kk",
    }
}

/// Runs `f` with the base library out of the way, then puts it back: the store **and** the file gateway stay
/// active between opens (`ensure_library`), gamefs in Replay mode answers file reads from the library's recorded
/// index, and `modsindex::serves` can claim another tree's GUIDs from the library's index. A card the library must
/// not answer (`card_is_foreign_to_library`) would otherwise be served the library's data through the back door --
/// the substitution this exists to stop. The same process opens cards of the library's own game before and after.
fn without_library<R>(lib: &Path, f: impl FnOnce() -> R) -> R {
    let _one = lock_original_open();
    // Held like a library: nobody reads one meanwhile, and `lib` is put back before anyone else goes on.
    let (mut gate, _) = wait_for_library(None);
    deactivate();
    crate::gamefs::deactivate();
    let _none = LibraryHold::taken(&mut gate, Some(lib.to_path_buf()));
    drop(gate);
    crate::gamefs::set_fallback(Vec::new());
    crate::gamefs::set_narrow_mods(None);
    f()
}

/// A path inside a sentence. An empty path is **not** a path: printed as one it makes a sentence that reads as if it
/// named a directory (`而  沒有 mods/` -- two spaces where the name should be), which is the same lie as a parameter
/// that was never filled in and looks fine. B 線 2026-12-04 found the empty game directory only because those two
/// spaces looked odd; the next one would not be so lucky.
pub(crate) fn shown_path(path: &Path) -> String {
    if path.as_os_str().is_empty() { "（沒有指定遊戲目錄）".to_owned() } else { path.display().to_string() }
}

/// Which installation was chosen and the one line that says so, given whether the one passed in has a `mods/` and what
/// `OK_GAME_ROOT` names. Pure, so the wording is testable without an installation or an environment.
fn installation_choice(given: &Path, given_has_mods: bool, env: Option<&Path>) -> (PathBuf, String) {
    if given_has_mods { return (given.to_owned(), format!("installation {} (as given)", given.display())); }
    match env {
        Some(env) => (env.to_owned(), format!("{} has no mods/, so OK_GAME_ROOT={} is used instead", shown_path(given), env.display())),
        // Still the given path: an empty one means "no installation", which the callers already handle. What must not
        // happen is choosing it silently.
        None => (given.to_owned(), format!("{} has no mods/ and OK_GAME_ROOT names no installation, so no installation is used", shown_path(given))),
    }
}

/// The installation a card's zipmods (and its missing-mod answer) come from: the one passed in, or -- when that one has
/// no `mods/` -- the one `OK_GAME_ROOT` names. **It says which, every time.**
///
/// The substitution used to be silent, and that cost two days: the reader's 設定 › 遊戲目錄 never reached Rust at all
/// (`OKPrepareCardEnvironment` reads `DefaultGame.ini` once), both checkouts' ini named a directory with no `mods/`, and
/// so nobody could say which tree an open had actually used -- the answer existed only in this one `if`. A silent
/// fallback and a quota that stops printing are the same thing: the moment to speak is the moment something other than
/// what was asked for happens (AGENTS.md 2026-12-04).
fn installation_for(what: &str, given: &Path) -> PathBuf {
    let env = std::env::var_os("OK_GAME_ROOT").map(PathBuf::from).filter(|g| g.is_dir());
    let (chosen, line) = installation_choice(given, given.join("mods").is_dir(), env.as_deref());
    eprintln!("ok-extract: {what}: {line}");
    chosen
}

#[cfg(test)]
mod installation_choice_tests {
    use super::*;

    /// Each of the three outcomes names itself, and **none of them can be mistaken for another**: the given one does
    /// not claim a substitution, and neither of the other two leaves a hole where a directory name should be.
    #[test]
    fn the_chosen_installation_says_which_one_it_is_and_never_prints_an_empty_path() {
        let given = Path::new("D:/KoikatuSunshinezz");
        let env = Path::new("F:/Koikatsu/Koikatsu1/Koikatu");

        let (chosen, line) = installation_choice(given, true, Some(env));
        assert_eq!(chosen, given, "a given installation with mods/ wins over the environment");
        assert!(line.contains("as given") && !line.contains("OK_GAME_ROOT"), "{line}");

        let (chosen, line) = installation_choice(given, false, Some(env));
        assert_eq!(chosen, env);
        assert!(line.contains("has no mods/") && line.contains("OK_GAME_ROOT=F:/Koikatsu/Koikatsu1/Koikatu"), "{line}");

        let (chosen, line) = installation_choice(given, false, None);
        assert_eq!(chosen, given, "nothing to substitute: the given path stays, and the line says so");
        assert!(line.contains("no installation is used"), "{line}");

        // The reverse test: an empty path is the case that used to read as a sentence about a directory. Whichever
        // outcome it takes, the line must say there is no game directory, and must not contain the two spaces that
        // an empty `display()` leaves behind (`而  沒有 mods/`).
        for env in [None, Some(env)] {
            let (_, line) = installation_choice(Path::new(""), false, env);
            assert!(line.contains("沒有指定遊戲目錄"), "an empty path must name itself as none: {line}");
            assert!(!line.contains("  "), "an empty path left a hole in the sentence: {line}");
        }
        assert_eq!(shown_path(Path::new("")), "（沒有指定遊戲目錄）");
        assert_eq!(shown_path(Path::new("D:/x")), "D:/x");
    }
}

/// An original KKS card (no `okLb`, no portable pack) opened from the base library plus its own zipmods:
/// the card's directory (loose `.zipmod`s) and the game's `mods/` (when `game` is a directory). Vanilla
/// data comes only from the library. None when no library is configured or the card is not original.
///
/// A card from the **other game** (a Koikatsu 1 card under a Sunshine library) is opened from its own
/// installation instead, never from the library: see `card_is_foreign_to_library`. Still `Some`, because every
/// caller reads None as "this is an OK/portable card" and falls back to the library itself -- returning None
/// here would hand the card to the library with its zipmods taken away, which is worse than today.
pub fn open_original_card(game: &Path, card: &Path, outfit: i32) -> Option<Result<crate::session::OkSession, String>> {
    let lib = configured_library()?;
    if is_library_card(card) { return None; }
    let bytes = std::fs::read(card).ok()?;
    if crate::portable::png_snapshot(&bytes).ok()?.1.is_some() { return None; }
    // Callers showing independent cards pass no game directory (or a configured one that is not installed):
    // the installation named by OK_GAME_ROOT still provides the card's zipmods.
    let game = &installation_for("open", game);
    // A Koikatsu 1 card is not this library's game. The library holds one game's vanilla data, and KK's and
    // Sunshine's id lists are different lists: opened from a Sunshine library, a KK card silently wears
    // whatever happens to carry its ids -- the reader drew `cat 110 id 2` スパッツ on cards the game shows nude,
    // left four hair slots bald, and reported not one missing mod (B 線 2026-12-04,
    // Docs/KK_CARD_COMPAT_PLAN_20261203.md 一之二). Its own installation is the only place its vanilla data is.
    if card_is_foreign_to_library(&bytes, &lib) {
        let kk = crate::card::card_is_kk(&bytes);
        let (card_game, other) = if kk { ("Koikatsu 1", "Sunshine") } else { ("Sunshine", "Koikatsu 1") };
        let held = library_game(&lib).map_or_else(|| format!("does not say which game it holds (so not {card_game}'s)"),
            |g| format!("holds {}'s", if g == "kk" { "Koikatsu 1" } else { "Sunshine" }));
        // **A card of the other game is opened from that game's own library**, beside the one in use -- the same
        // road as any other card (`open_with_zipmods`: the narrow view, the card's zipmods, the installation's mods
        // by name). Its vanilla ids then come from its own game's lists, which is the whole point: the two games'
        // id lists are different lists, and reading one from the other is what drew スパッツ on a card the game shows
        // nude and left four hair slots bald, with not one missing mod reported (B 線 2026-12-04).
        if let Some(own) = library_for_card_game(&lib, if kk { "kk" } else { "kks" }) {
            LAST_OPEN.lock().unwrap().clone_from(&format!("{card_game} card from the {card_game} base library at {} \
                (the library in use, {}, {held})", own.display(), lib.display()));
            eprintln!("ok-extract: {}: {}", card.display(), LAST_OPEN.lock().unwrap());
            return Some(open_with_zipmods(&own, game, card, outfit));
        }
        // No library for that game on this machine. The card is **still opened** -- the user's rule is that a card
        // always shows a character and what is missing is simply missing (2026-12-17) -- but nothing of the other
        // game's vanilla numbering may stand in for it, because a wrong part looks right and a missing one does not.
        // Said plainly, on both sides, naming what will not be there.
        let line = format!("ok-extract: {} is a {card_game} card and this machine has no {card_game} base library \
            (base_kk1 beside {}; the one in use {held}). It opens anyway: body, head, face and skeleton are drawn, \
            and the hair falls back to the default hair rather than nothing -- but its {card_game} vanilla clothes, \
            hair and accessories are NOT drawn from {other} data of the same number, they are listed as missing. \
            Mods it names are still looked for in the installation and beside the card.",
            card.display(), lib.display());
        eprintln!("{line}");
        crate::ffi::ffi_log(0, &line);
        LAST_OPEN.lock().unwrap().clone_from(&format!("{card_game} card without a {card_game} base library: \
            vanilla parts missing, not substituted"));
        return Some(open_with_zipmods(&lib, game, card, outfit));
    }
    Some(open_with_zipmods(&lib, game, card, outfit))
}

thread_local! { static CARD_DIR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) }; }
/// `open_original_card` for a card kept somewhere other than its zipmods: `dir` stands in for the card's directory (the
/// loose zipmods beside it). A portable card's clothing states open its embedded original from `.okstates/<hash>/`,
/// which lost the zipmods beside the portable card: 花火 had no skirt, gloves or ornaments after 套用 (2026-11-12).
pub fn open_original_card_beside(game: &Path, card: &Path, dir: &Path, outfit: i32) -> Option<Result<crate::session::OkSession, String>> {
    struct Reset(Option<PathBuf>);
    impl Drop for Reset { fn drop(&mut self) { let previous = self.0.take(); CARD_DIR.with(|c| *c.borrow_mut() = previous); } }
    let _reset = Reset(CARD_DIR.with(|c| c.replace(Some(dir.to_owned()))));
    open_original_card(game, card, outfit)
}

/// `f` over what `open_original_card` opens this card from, without opening it: the base library of its own game (what
/// `f` is given), its zipmods and the narrow view, held as an open holds them. None where `open_original_card` is, and on
/// a thread that already holds an original card's open.
pub(crate) fn as_original_open<R>(game: &Path, card: &Path, f: impl FnOnce(&Path) -> Result<R, String>) -> Option<Result<R, String>> {
    let lib = configured_library()?;
    if is_library_card(card) || holds_library() || HOLDS_ORIGINAL_OPEN.with(|h| h.get()) > 0 { return None; }
    let bytes = std::fs::read(card).ok()?;
    if crate::portable::png_snapshot(&bytes).ok()?.1.is_some() { return None; }
    let game = installation_for("open", game);
    let own = card_is_foreign_to_library(&bytes, &lib)
        .then(|| library_for_card_game(&lib, if crate::card::card_is_kk(&bytes) { "kk" } else { "kks" })).flatten().unwrap_or(lib);
    Some(with_zipmods(&own, &game, card, || f(&own)))
}

/// `open_original_card` for an explicit library (tools).
pub fn open_with_zipmods(lib: &Path, game: &Path, card: &Path, outfit: i32) -> Result<crate::session::OkSession, String> {
    with_zipmods(lib, game, card, || {
        let (zips, card_dirs) = crate::gamefs::fallback_summary();
        let session = crate::session::open(lib, Some(card), outfit)?;
        LAST_OPEN.lock().unwrap().clone_from(&format!("original card from the OK base library + its zipmods \
            (named zipmods {zips}, card directory {card_dirs}, {})", if LAST_FROM_CACHE.load(Ordering::Relaxed) { "cached session".to_owned() }
            else { format!("zipmod data used {}", crate::gamefs::fallback_used()) }));
        Ok(session)
    })
}

/// The mods an original card names (sideloader resolve list) that its open finds in no zipmod: not recorded by the
/// library, not beside the card, not in the installation (`game`, else OK_GAME_ROOT). The same view and GUID lookup
/// as `open_original_card`. Empty for OK cards and portable cards, which carry their parts. Sorted GUIDs.
pub fn card_absent_mods(game: &Path, card: &Path) -> Result<Vec<String>, String> {
    let lib = configured_library().ok_or("OK base library not configured")?;
    let bytes = std::fs::read(card).map_err(|e| format!("{}: {e}", card.display()))?;
    if is_library_card(card) || crate::portable::png_snapshot(&bytes).ok().is_some_and(|s| s.1.is_some()) { return Ok(Vec::new()); }
    let info = crate::card::parse_card(card)?;
    let mut wanted: std::collections::HashSet<String> = info.resolves.iter().map(|r| r.mod_id.clone()).filter(|g| !g.is_empty()).collect();
    // **Plus every id the open itself could not place.** The resolve list is not all a card asks for: a Material
    // Editor shader's mod, an item's own archive and other per-item questions come later in the open, and they were
    // not in this answer at all -- 拾光 asked for `Augh.MinimalShadow` and `jq_lty_szn` after its resolve list and
    // the reader's 「缺少 N 個 mod」 said nothing about them (2026-12-17). `modsindex` keeps the ids of the open that
    // just ran (cleared when the next card starts), so the union is what the user is looking at. What is not a mod to
    // go and find (a StripAll-ed legacy id, an UncensorSelector part) still drops out below, through `classify`.
    // **This card's** open's ids only: the list is the process's, and another card's open or a thread of no open may
    // have written it since (`modsindex::unanswered_guids_of`, `absent_mods_scope_tests`, 2026-12-21). Its digest in
    // either parse mode, since the open's mode is not this one's.
    let digests: Vec<u64> = [false, true].iter()
        .filter_map(|&mode| crate::card::parse_card_bytes_mode(&bytes, 0, mode).ok().map(|c| c.source_digest)).collect();
    wanted.extend(crate::modsindex::unanswered_guids_of(&digests));
    let wanted = wanted;
    if wanted.is_empty() { return Ok(Vec::new()); }
    let game = &installation_for("absent mods", game);
    let installed_mods = game.join("mods");
    if crate::modsindex::installation_managed(&installed_mods)
        && crate::modsindex::installed_db(&installed_mods).is_none() {
        return Err("OKMODS_UNDETERMINABLE: the configured installation's mod index is unavailable; use Rebuild mod index in Game directory settings.".into());
    }
    // A card from the other game does not open from the library (`open_original_card`), so neither can this
    // question be answered from it: the library's recorded mods are the other game's. Ask the installation that
    // opens it, which is the only tree that answers for this card.
    // A card of the other game is opened from that game's own library (`open_original_card`), so this question is
    // answered the same way: that library, and the index of whatever installation is set -- which is where the
    // player's mods are, whichever game they belong to. Only with no library for the card's game is the old route
    // left, and even then it no longer refuses for want of a `mods/`: a card with no installation simply has no mod
    // to find, which is an empty list and not "undeterminable" (2026-12-17).
    let lib = if card_is_foreign_to_library(&bytes, &lib) {
        library_for_card_game(&lib, if crate::card::card_is_kk(&bytes) { "kk" } else { "kks" }).unwrap_or(lib)
    } else { lib };
    if card_is_foreign_to_library(&bytes, &lib) {
        if !game.join("mods").is_dir() { return Ok(Vec::new()); }
        let mut absent = without_library(&lib, || {
            let found = crate::mods::find_guids(&game.join("mods"), Some(&wanted));
            let vanilla = crate::list::load_characustom_dir_shared(&game.join("abdata/list/characustom"));
            wanted.iter().filter(|g| !found.contains_key(*g))
                .filter(|g| matches!(crate::modsindex::classify(game, g), crate::modsindex::Unplaced::Missing))
                .filter(|g| !every_row_found_a_matching_id(&info, &vanilla, g))
                .cloned().collect::<Vec<String>>()
        });
        absent.sort();
        return Ok(absent);
    }
    // An index that is not usable makes this question **undeterminable**, not "everything is missing". Answering it
    // anyway is what told the user on 2026-11-24 that Illya lacked 42 mods they all had (a schema 1 index under a
    // build needing schema 2 reads as zero GUIDs). The caller shows the resource-pack notice instead; the prefix is
    // how it tells this apart from a real failure.
    // Which index has to be usable is the one that will answer: the one built from the installation that is set,
    // which need not be this library's (a Koikatsu 1 card opens base_kk1 while the player's mods are indexed in
    // base_v1 -- asking base_kk1's health there called a perfectly answerable question undeterminable).
    let health = crate::modsindex::health_of(&lib);
    if !health.is_ok() && !crate::modsindex::usable_for_tree(&game.join("mods")) {
        return Err(format!("OKMODS_UNDETERMINABLE: 無法判定缺哪些 mod，基礎庫的 mod 索引不可用（{health:?}）。\
            先照資源包版本的提示修好索引，這份清單才有意義。"));
    }
    // Only ids that are really missing: a legacy id the installation migrates away (`kks.co_bra_00`) and an
    // UncensorSelector part id (`SAC.innie`) are not mods to go looking for, and listing them on the reader's screen
    // or in the MCP answer would bury the one that matters (`modsindex::classify`, 2026-11-24).
    let mut absent = with_zipmods(&lib, game, card, || {
        let found = crate::mods::find_guids(&lib.join("mods"), Some(&wanted));
        let vanilla = crate::list::load_characustom_dir_shared(&lib.join("abdata/list/characustom"));
        Ok(wanted.iter().filter(|g| !found.contains_key(*g))
            .filter(|g| matches!(crate::modsindex::classify(game, g), crate::modsindex::Unplaced::Missing))
            .filter(|g| !every_row_found_a_matching_id(&info, &vanilla, g))
            .cloned().collect::<Vec<String>>())
    })?;
    absent.sort();
    Ok(absent)
}

/// **A GUID the installation lacks that the original still does not report as missing.**
///
/// Sideloader shows the missing-mod error per resolve row, and one of its three branches does not show it at all:
/// when the id the card stored exists in that category's list and the row's `MainAB` is **not** a plain vanilla one,
/// it only logs "Missing mod detected [guid] but matching ID found" and keeps the id
/// (kk_decomp `Sideloader.AutoResolver/UniversalAutoResolver.cs:1045`, against `ShowGUIDError` at `:1033` and
/// `:1050`). So that GUID never reaches the player's list. We counted it, which is the whole of card 12's 50 against
/// the original's 48 (B 線 2026-12-04).
///
/// **Every** row of that GUID must find a matching id: Sideloader shows the error as soon as one row does not, and
/// a GUID named by several rows is one entry in the list.
/// `OK_NO_MATCHING_ID=1` turns the rule off, which is this list's reverse test: the two entries it drops must come
/// back and the count must rise by exactly two.
fn every_row_found_a_matching_id(info: &crate::card::CardInfo, vanilla: &crate::list::ChaListCatalog, guid: &str) -> bool {
    if std::env::var("OK_NO_MATCHING_ID").as_deref() == Ok("1") { return false }
    let mut rows = info.resolves.iter().filter(|r| r.mod_id == guid).peekable();
    if rows.peek().is_none() { return false }
    rows.all(|r| {
        // No key for the category means we cannot run the original's `MainAB` test on it, and a test we cannot run
        // is not a pass: the GUID stays in the list.
        let Some(key) = crate::list::category_key_with_textures(r.category_no) else { return false };
        vanilla.get(r.category_no, r.slot)
            .is_some_and(|e| !crate::list::id_is_a_vanilla_coincidence_keyed(e, r.category_no, Some(key)))
    })
}

/// **A card's 「缺少 N 個 mod」 is its own open's.** `card_absent_mods` adds the ids that card's open could not place
/// (`modsindex::unanswered_guids`), and that list was one per process: whatever asked the GUID index next and was not
/// answered -- the maker's grid on another thread, another card's open -- wrote into it, and the reader then told the
/// user this card lacked mods it does not use. A real open of one of the game's own cards, then (a) a thread of no
/// open that is refused an id, and (b) another card's open that starts and is refused one: neither id may appear in
/// this card's answer, and what it says may only shrink (after (b) the card's own list is gone -- it is one open's,
/// not kept across cards).
#[cfg(test)]
mod installation_reads_recorded_tests {
    /// A card converted from the game's mods opens strictly from what it carries. The card is the one that showed it
    /// (19重绘爱莉希雅女仆v1.1.png): its `[nashi]babydoll` and `[ryo2003] stiletto3` bundles were read through their real
    /// installation path while converting and never recorded, so the strict open failed on two `GAMEFS zip-entry`
    /// gaps (`gamefs::installation_mods_key`, 2026-12-21). Reverse-tested: with that function answering `None` the
    /// strict open below fails naming those two entries.
    #[test]
    #[ignore = "converts one of the game's cards against the base library: needs both; run alone \
        (`-- --ignored a_converted_card_carries_what_it_read_from_the_installation`)"]
    fn a_converted_card_carries_what_it_read_from_the_installation() {
        let lib = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/IndependentResources/base_v1");
        assert!(lib.join("sources.okidx").is_file(), "INSTREC needs the base library at {}", lib.display());
        let game = crate::test_support::game_path("");
        let card = game.join("UserData/chara/female/19重绘爱莉希雅女仆v1.1.png");
        assert!(card.is_file(), "INSTREC needs the game's card {} (OK_TEST_GAME_ROOT)", card.display());
        let (_, parts, made, _) = super::make_ok_card(&lib, &game, &card).expect("the card converts");
        // Nothing the conversion kept in this process may answer the strict open in its place.
        crate::unity::release_bundle_caches();
        crate::clear_entry_memo();
        if let Some(store) = super::active() { store.forget_models(); }
        let opened = super::open_outfits_reporting(&lib, &made, "strict", true);
        let (digest, _) = opened.unwrap_or_else(|e| panic!("the converted card does not open from itself: {e}"));
        let strict_parts = digest.map(|(_, p)| p).expect("outfit 0's digest");
        eprintln!("INSTREC converted parts={parts} strict parts={strict_parts}");
        assert_eq!(strict_parts, parts, "the strict open assembled a different number of parts than the conversion");
    }

    /// An OK card that lacks what a newer open asks is **topped up**, not made again (`top_up_ok_card`): it opens
    /// strictly afterwards, and everything it carried is still there byte for byte. The "old" card is the converted
    /// card with one third-party archive taken out of its pack and its answers about it removed -- what a card made
    /// before an open learned to read that archive looks like -- plus a sentinel answer and a sentinel pack file no
    /// conversion makes, which only a top-up can keep (a card made again from its data has neither). Reverse-tested:
    /// with `top_up_ok_card` failing at once, `remake_ok_card` makes the card again and the sentinels are gone.
    #[test]
    #[ignore = "converts one of the game's cards twice against the base library: needs both; run alone \
        (`-- --ignored an_old_card_is_topped_up_and_keeps_what_it_carried`)"]
    fn an_old_card_is_topped_up_and_keeps_what_it_carried() {
        use super::*;
        let lib = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/IndependentResources/base_v1");
        assert!(lib.join("sources.okidx").is_file(), "TOPUP needs the base library at {}", lib.display());
        let game = crate::test_support::game_path("");
        let card = game.join("UserData/chara/female/19重绘爱莉希雅女仆v1.1.png");
        assert!(card.is_file(), "TOPUP needs the game's card {} (OK_TEST_GAME_ROOT)", card.display());
        let (_, _, made, _) = make_ok_card(&lib, &game, &card).expect("the card converts");
        // Make it old: no `[nashi]babydoll` in its pack, no answer naming it.
        let gone = "babydoll";
        let mut pack: CardPack = bincode::deserialize(&decode_card_pack_bytes(png_chunk(&made, PACK_CHUNK).expect("a pack")).unwrap()).unwrap();
        let zips_before = pack.index.zips.len();
        pack.index.zips.retain(|k, _| !k.contains(gone));
        assert!(pack.index.zips.len() < zips_before, "the converted card's pack holds no {gone} archive to take out");
        pack.index.files.insert("zz/top-up-sentinel.txt".into(), crate::gamefs::Entry::Data(b"kept".to_vec()));
        let mut answers: crate::tree_answers::Table = (*crate::tree_answers::parse(&made).expect("answers")).clone();
        let answers_before = answers.len();
        answers.retain(|(_, key), value| !String::from_utf8_lossy(key).contains(gone) && !String::from_utf8_lossy(value).contains(gone));
        eprintln!("TOPUP removed {} answer(s) naming {gone}", answers_before - answers.len());
        answers.insert(("zz-top-up-sentinel".into(), b"q".to_vec()), b"a".to_vec());
        let old = crate::tree_answers::with_chunk(&made, PACK_CHUNK, &encode_card_pack(&pack).unwrap()).unwrap();
        let old = crate::tree_answers::with_answers(&old, &crate::tree_answers::encode(answers.clone()).unwrap()).unwrap();
        let dir = lib.join("work").join(format!("topup_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("old.png");
        std::fs::write(&path, &old).unwrap();
        let (_, _, result, _) = remake_ok_card(&lib, &game, &path).expect("the old card is made to open again");
        let _ = std::fs::remove_dir_all(&dir);
        // It opens strictly, in a process of its own.
        let checked = dir.with_extension("png");
        std::fs::write(&checked, &result).unwrap();
        let out = std::process::Command::new(ok_extract_exe(&lib).unwrap()).arg("X:/NoGame").arg("--oklib").arg("strict-check")
            .arg(&lib).arg(&checked).stderr(std::process::Stdio::null()).output().unwrap();
        let _ = std::fs::remove_file(&checked);
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains("OKSTRICT ok"), "the topped-up card does not open from itself: {}", text.lines().find(|l| l.starts_with("OKSTRICT")).unwrap_or("no result"));
        // Every answer it carried, byte for byte; the archive is back in its pack.
        let after = crate::tree_answers::parse(&result).expect("answers after");
        for (key, value) in &answers {
            assert_eq!(after.get(key), Some(value), "answer {:?} {} changed or went missing", key.0, String::from_utf8_lossy(&key.1));
        }
        let pack_after: CardPack = bincode::deserialize(&decode_card_pack_bytes(png_chunk(&result, PACK_CHUNK).unwrap()).unwrap()).unwrap();
        assert!(pack_after.index.files.contains_key("zz/top-up-sentinel.txt"), "the card's own pack file went missing: it was made again, not topped up");
        assert!(pack_after.index.zips.keys().any(|k| k.contains(gone)), "the {gone} archive was not added back");
        assert_eq!(card_identity(&result), card_identity(&old), "okId changed");
        eprintln!("TOPUP ok answers kept={} zips {}->{}", answers.len(), pack.index.zips.len(), pack_after.index.zips.len());
    }
}

#[cfg(test)]
mod absent_mods_scope_tests {
    #[test]
    #[ignore = "opens one of the game's cards and writes the process-wide unanswered-id list: needs the game and the \
        base library; run alone (`-- --ignored a_cards_absent_mods_are_its_own`)"]
    fn a_cards_absent_mods_are_its_own_opens_and_no_one_elses() {
        if std::env::var_os("OK_BASE_LIBRARY").is_none() {
            std::env::set_var("OK_BASE_LIBRARY", std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/IndependentResources/base_v1"));
        }
        let game = crate::test_support::game_path("");
        let dir = game.join("UserData/chara/female");
        let mut pngs: Vec<_> = std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("ABSENTSCOPE needs the game's cards (OK_TEST_GAME_ROOT): {}: {e}", dir.display()))
            .flatten().map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')))
            .collect();
        pngs.sort();
        let card = pngs.into_iter().find(|p| crate::card::parse_card(p).is_ok_and(|c| c.resolves.iter().any(|r| !r.mod_id.is_empty())))
            .expect("a card of the game that names a mod");
        super::open_original_card(&game, &card, 0).expect("an original card").expect("it opens");
        // The counter-case first, so the scoping cannot pass by dropping everything: an id asked for late by this
        // card's own open (on an open's thread, the list still this card's) is in its answer -- which is also what
        // shows that the open's digest and this question's digest are the same card's (the parse modes differ).
        let own_late = "zz.ok.a-mod-this-cards-own-open-asked-for-late";
        crate::modsindex::refuse("guid", own_late);
        let own = super::card_absent_mods(&game, &card).expect("its absent mods");
        assert!(own.iter().any(|g| g == own_late), "an id this card's own open could not place is missing from its answer: {own:?}");
        let (stranger, other_card) = ("zz.ok.a-mod-a-thread-of-no-open-asked-for", "zz.ok.a-mod-another-cards-open-asked-for");
        // (a) A thread of no open -- the maker's grid -- asks the index for a mod and is refused.
        std::thread::spawn(move || { let _no_open = super::library_reads_of_no_open(); crate::modsindex::refuse("guid", stranger); }).join().unwrap();
        let after_a = super::card_absent_mods(&game, &card).expect("its absent mods");
        // (b) Another card's open starts and is refused a mod of its own.
        crate::modsindex::begin_card_refusals();
        crate::modsindex::refuse("guid", other_card);
        let after_b = super::card_absent_mods(&game, &card).expect("its absent mods");
        eprintln!("ABSENTSCOPE card={} own={own:?} after_a={after_a:?} after_b={after_b:?}", card.display());
        for (when, list) in [("a thread of no open was refused", &after_a), ("another card's open was refused", &after_b)] {
            assert!(!list.iter().any(|g| g == stranger || g == other_card), "after {when}, this card's absent mods name a mod it never asked for: {list:?}");
            assert!(list.iter().all(|g| own.contains(g)), "after {when}, this card's absent mods grew: {own:?} -> {list:?}");
        }
    }
}

#[cfg(test)]
mod matching_id_tests {
    use super::*;

    /// Sideloader's three branches for an unresolvable GUID, as the **missing-mod list** sees them: only
    /// "matching ID found" keeps it out of the list, and a GUID named by several rows needs every one of them.
    #[test]
    fn only_a_matching_id_on_every_row_keeps_a_guid_out_of_the_list() {
        let row = |cat, id, main_ab: &str| crate::list::ListEntry { category_no: cat, id, name: "x".into(),
            main_ab: main_ab.into(), ..Default::default() };
        let mut vanilla = crate::list::ChaListCatalog::default();
        vanilla.by_id.insert((105, 40), row(105, 40, "some/pack/jubei_top.unity3d")); // a mod's own row
        vanilla.by_id.insert((106, 7), row(106, 7, "chara/co_bot_00.unity3d"));       // a plain vanilla row
        let card = |rows: &[(i32, i32)], guid: &str| crate::card::CardInfo {
            resolves: rows.iter().map(|(cat, slot)| crate::card::ResolveInfo { mod_id: guid.to_owned(),
                slot: *slot, local_slot: *slot, property: String::new(), category_no: *cat, name: "x".into(), migrated_from: None, slot_before_migration: None, by_number: false }).collect(),
            ..Default::default() };

        // 1. the id is there and the row is not a plain vanilla one -> "Missing mod detected but matching ID found"
        assert!(every_row_found_a_matching_id(&card(&[(105, 40)], "Alvarna.YagyuJubei"), &vanilla, "Alvarna.YagyuJubei"));
        // 2. the id is there and the row IS a plain vanilla one -> ShowGUIDError, so it is listed
        assert!(!every_row_found_a_matching_id(&card(&[(106, 7)], "g"), &vanilla, "g"));
        // 3. no row of that category has the id -> ShowGUIDError, so it is listed
        assert!(!every_row_found_a_matching_id(&card(&[(105, 999)], "g"), &vanilla, "g"));
        // 4. several rows, one of which shows the error -> listed (the error is shown as soon as one does)
        assert!(!every_row_found_a_matching_id(&card(&[(105, 40), (106, 7)], "g"), &vanilla, "g"));
        // 5. the GUID names no row at all: nothing to find a matching id with
        assert!(!every_row_found_a_matching_id(&card(&[(105, 40)], "other"), &vanilla, "g"));
        // 6. a category whose key we do not know: the original's MainAB test cannot be run, and a test that cannot
        //    be run is not a pass.
        vanilla.by_id.insert((7777, 1), row(7777, 1, "some/pack/x.unity3d"));
        assert!(!every_row_found_a_matching_id(&card(&[(7777, 1)], "g"), &vanilla, "g"));
    }
}

/// **Is a card being opened right now?** The rule "an open never scans the whole mods tree" (the user, 2026-12-17)
/// is about opens, not about the offline tools that *build* the library -- `mods-index`, `shared-ignore` and
/// `convert` walk the tree on purpose, and a test that builds a temporary tree and asks where a legacy id went is
/// doing the same thing. Scoping by this flag keeps the one from taking the other's answer away: without it,
/// `mods::migration_tests::tree_scan_places_a_migrate_all_legacy_guid` lost its answer to the open's rule, because
/// some earlier test had left a library active (2026-12-17).
static OPENING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub fn card_open_in_progress() -> bool { OPENING.load(Ordering::Relaxed) > 0 }

/// Whether the open that just finished put the card's own uncensor body on her, recorded **while** it happened.
/// Asking afterwards does not work: the question "is this body id installed?" is answered against the library when
/// the redirect to the installation is no longer in force, and the answer then depends on which card ran before
/// (2026-12-17).
static BODY_REPLACED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn begin_card_body() { BODY_REPLACED.store(false, Ordering::Relaxed); HIDDEN_BY.lock().unwrap_or_else(|e| e.into_inner()).clear(); }

/// **Who turned a part off.** A part that loaded and is not drawn used to leave no trace at all: three thousand
/// lines of `OK_DIAG` on the first failing card of the whole-collection walk held no `render_visible`, no "hidden",
/// nothing -- and the card looked like a failed open (2026-12-17). Every place that clears `render_visible` says so
/// here: the first part of each reason gets a line, and the count goes out on the card's `OKPARTS` as `hidden_by=`.
static HIDDEN_BY: std::sync::Mutex<std::collections::BTreeMap<String, (usize, String)>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());
pub fn note_hidden(reason: &str, part: &str) {
    let mut by = HIDDEN_BY.lock().unwrap_or_else(|e| e.into_inner());
    let entry = by.entry(reason.to_owned()).or_insert_with(|| (0, part.to_owned()));
    entry.0 += 1;
    if entry.0 == 1 {
        crate::profile::line(format!("OKHIDDEN {reason}: `{part}` loaded and is not drawn"));
    }
}
/// `reason:count`, in reason order; empty when every part that loaded is drawn.
pub fn hidden_by() -> String {
    HIDDEN_BY.lock().unwrap_or_else(|e| e.into_inner()).iter()
        .map(|(reason, (n, _))| format!("{reason}:{n}")).collect::<Vec<_>>().join(",")
}
pub fn note_card_body_replaced() { BODY_REPLACED.store(true, Ordering::Relaxed); }
pub fn card_body_replaced() -> bool { BODY_REPLACED.load(Ordering::Relaxed) }
struct OpeningGuard;
impl OpeningGuard {
    fn new() -> OpeningGuard { OPENING.fetch_add(1, Ordering::Relaxed); OpeningGuard }
}
impl Drop for OpeningGuard { fn drop(&mut self) { OPENING.fetch_sub(1, Ordering::Relaxed); } }
/// For the gate's own tests: stand in a card open without opening a card.
#[cfg(test)]
pub(crate) fn test_card_open_guard() -> impl Drop { OpeningGuard::new() }

/// **One open's answer may not decide another's parts.** The reader opens a card in the foreground while it
/// prewarms another in the background, and a conversion can run beside both; `opening_original_card` was first
/// written as a process-wide `AtomicBool`, which an OK card opening at the same moment would have read as "an
/// original card is open" and resolved a bare id it has no recorded answer for -- the failure this change is
/// about, arriving by another door (2026-12-18).
///
/// Reverse test: make `NARROW_OPEN` a `static AtomicBool` again and the spawned thread reads `true`.
#[test]
fn the_original_card_open_flag_is_one_opens_own() {
    let restore = NarrowOpenGuard(NARROW_OPEN.with(|n| n.replace(true)));
    assert!(opening_original_card(), "the thread that set it reads it back");
    assert!(!std::thread::spawn(opening_original_card).join().unwrap(),
        "another thread -- the reader's background prewarm, a conversion, an OK card opening beside this one -- \
        must not inherit it");
    drop(restore);
    assert!(!opening_original_card(), "and it is put back when the open ends");
}

/// Runs `f` with the library active and the card's zipmods as fallback (card directory, the game's mods/).
/// Fallback directories are process-wide: one original card at a time.
pub fn with_zipmods<R>(lib: &Path, game: &Path, card: &Path, f: impl FnOnce() -> Result<R, String>) -> Result<R, String> {
    with_zipmods_view(lib, game, card, &[], true, f)
}

/// Where a card's zipmods come from: an installation (its `mods/` and its settings), or only a zipmod folder named
/// `mods` (no game: the shadow ramp and UncensorSelector settings are the shared resources'). (root whose `mods/` is
/// searched, whether the root's settings are read)
pub fn zipmod_source(game: &Path) -> (PathBuf, bool) {
    match (game.file_name(), game.parent()) {
        (Some(name), Some(parent)) if name.eq_ignore_ascii_case("mods") && game.is_dir() => (parent.to_owned(), false),
        _ => (game.to_owned(), true),
    }
}

/// `with_zipmods` plus game zipmods the card uses without naming them (`extra`). A conversion (make_ok_card) sees
/// the whole mods tree: its recorded answers (okLt) are what OK cards open with.
fn with_zipmods_and<R>(lib: &Path, game: &Path, card: &Path, extra: &[PathBuf], f: impl FnOnce() -> Result<R, String>) -> Result<R, String> {
    with_zipmods_view(lib, game, card, extra, false, f)
}

/// `with_zipmods_and`; `narrow`: the open sees only the archives the card needs under mods/ (gamefs::NarrowMods).
fn with_zipmods_view<R>(lib: &Path, game: &Path, card: &Path, extra: &[PathBuf], narrow: bool, f: impl FnOnce() -> Result<R, String>) -> Result<R, String> {
    let _one = lock_original_open();
    let _opening = OpeningGuard::new();
    crate::looks::step("read");
    let _library = hold_library(lib)?;
    crate::looks::step("ensured");
    let (game, settings) = zipmod_source(game);
    let game = game.as_path();
    // The tree this open really reads: a conversion records its answers against the library (`tree_answers::begin`),
    // but the archives come from here, so the recorder has to know this root too or it cannot express a single one of
    // them and drops the answer (tree_answers::ALSO says what that cost).
    crate::tree_answers::use_tree(&game.join("mods"));
    let mut roots = Vec::new();
    let dir = CARD_DIR.with(|c| c.borrow().clone()).or_else(|| card.parent().map(Path::to_path_buf));
    // A library with no shared-mods list used to turn the view off, and an open then read the whole tree -- the same
    // 14,926-archive walk by another door (2026-12-17). An open must never do that, so the view stays: the card sees
    // what it names and what lies beside it, and the shared mods are simply not visible, which costs parts, not
    // minutes. It is said once, with the way out, because "a few parts are missing" is otherwise unattributable.
    // `OK_WHOLE_MODS_TREE=1` is the command line's diagnostic switch and nothing else sets it.
    let narrow = narrow && std::env::var_os("OK_WHOLE_MODS_TREE").is_none();
    // Up before `card_zipmods` below, because what the compatibility resolve may touch decides which archives
    // the view is built with (`card::bare_texture_slots` -> `opening_original_card`).
    let _narrow_open = NarrowOpenGuard(NARROW_OPEN.with(|n| n.replace(narrow)));
    if narrow && !crate::okstrict::shared_list_available() {
        let line = format!("ok-extract: {} has no shared-mods list (shared_mods.txt + models/.gitignore), so this \
            open sees only what the card names and what is beside it -- shared mods (uncensor bodies, global fixes, \
            shadow ramps) are invisible and their parts will be missing. Rebuild it with: ok-extract <game> --oklib \
            shared-ignore {}", lib.display(), lib.display());
        eprintln!("{line}");
        crate::ffi::ffi_log(0, &line);
    }
    // The archives the narrow view shows: the card's directory's, and the installation's that declare its GUIDs.
    let mut needed: Vec<PathBuf> = Vec::new();
    crate::looks::step("list");
    if let Some(dir) = &dir {
        if narrow {
            // The name first: asked the other way round, every file beside the card was looked up on disk (0.7 s of an open
            // in a folder of some thousand files, 2026-12-23).
            needed.extend(std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zipmod") || e.eq_ignore_ascii_case("zip")) && p.is_file()));
        }
        crate::looks::step("beside");
        roots.push(crate::gamefs::Fallback { root: dir.to_owned(), loose_mods: true, files: Vec::new(), installation: false, settings: false });
    }
    let installed = !game.as_os_str().is_empty() && game.is_dir() && crate::gamefs::normalize(game) != crate::gamefs::normalize(lib);
    if installed {
        let t = std::time::Instant::now();
        let mut files = card_zipmods(game, card);
        crate::looks::step("zipmods");
        if std::env::var_os("OK_TIMING").is_some() { eprintln!("OKTIME card_zipmods {:.2}s ({} zips)", t.elapsed().as_secs_f64(), files.len()); }
        for z in extra { if !files.contains(z) { files.push(z.clone()); } }
        needed.extend(files.iter().cloned());
        roots.push(crate::gamefs::Fallback { root: PathBuf::new(), loose_mods: false, files, installation: false, settings: false });
        // Last: the installation itself, as the game sees it (zipmods the card uses without naming them, its
        // UncensorSelector configuration), for what this checkout's library does not hold.
        roots.push(crate::gamefs::Fallback { root: game.to_owned(), loose_mods: false, files: Vec::new(), installation: true, settings });
    }
    crate::gamefs::set_card_settings(card_settings_of(card));
    crate::gamefs::set_fallback(roots);
    crate::looks::step("fallback");
    struct FallbackGuard;
    impl Drop for FallbackGuard {
        fn drop(&mut self) {
            *MOUNTED_PACK.lock().unwrap_or_else(|e| e.into_inner()) = String::new();
            *MOUNTED_PACK_MODS.lock().unwrap_or_else(|e| e.into_inner()) = String::new();
            crate::gamefs::set_card_settings(None);
            crate::gamefs::set_fallback(Vec::new());
        }
    }
    let _guard = FallbackGuard;
    set_view_pack_ids();
    if narrow {
        let t = std::time::Instant::now();
        // A game-wide shadow ramp can come from a mod the card never names.
        let mods = game.join("mods");
        if installed && crate::modsindex::installed_db(&mods).is_some() {
            if let Some((_, guid)) = crate::material_editor::configured_ramp_selection(lib).filter(|(_, guid)| !guid.is_empty()) {
                if let Some(path) = crate::modsindex::guid_archive(&mods, &guid) {
                    if !needed.contains(&path) { needed.push(path); }
                }
            }
        }
        // No installation: the card's GUIDs can only be found among the library's records (one lookup over its tree).
        // With one, the installation is what the game loads: a GUID it does not declare is a mod the game lacks too.
        let mut keys = Vec::new();
        if !installed {
            let wanted = card_wanted_guids(card);
            if !wanted.is_empty() {
                let root = crate::gamefs::normalize(lib);
                for p in crate::mods::find_guids(&lib.join("mods"), Some(&wanted)).into_values() {
                    if let Some(rest) = crate::gamefs::normalize(&p).strip_prefix(&root).and_then(|r| r.strip_prefix('/')) { keys.push(rest.to_owned()); }
                }
            }
        }
        // The UncensorSelector body and genitals the card names must be in the view (shared uncensor packs, or an
        // archive declaring the GUID). One that is not used to give up the view and open the whole tree -- which
        // means reading all ~7,300 zipmods one at a time: the user's card took 169.5 s there, of which ~6 s was CPU
        // (2026-12-17, Docs/ERROR_LOG.md). The index already knows which archive declares which part, so the one
        // archive that has it joins the view instead, and the tree is never walked.
        //
        // A GUID nothing declares is **not** an error and not a reason to widen: the original's `BodyDictionary` is a
        // case-sensitive `Dictionary`, so a name it does not hold simply takes the default body
        // (`kks_decomp .../UncensorSelector.cs:1457`). The card opens, with the stock body -- which is what the game
        // shows for it too. `OK_WHOLE_MODS_TREE=1` (checked where `narrow` is decided) still opens with the whole
        // tree, for measuring against this.
        // **The view goes up first, and the question is asked inside it.** `uncensor_guid_known` reaches
        // `uncensor_sources_in_tree`, which lists `mods/` and opens every archive the index does not know; with no
        // view up that listing is the whole tree, which is the walk this whole change exists to remove. On this
        // machine nearly every archive is in the index, so asking first cost only a dozen opens and measured as
        // nothing -- on a player's machine, whose mods our index was never built from, it is the walk again
        // (caught in review, 2026-12-17). Between entering this function and the line below, no zipmod is opened.
        crate::looks::step("ramp");
        let mut view = crate::gamefs::NarrowMods::new(game, &needed, &keys);
        let mut count = view.len();
        crate::gamefs::set_narrow_mods(Some(view));
        set_view_pack_ids();
        crate::looks::step("view");
        let mut unknown: Vec<String> = Vec::new();
        let mut added = false;
        for guid in card_uncensor_guids(card).into_iter().filter(|g| !crate::mods::uncensor_guid_known(lib, g)) {
            // Index only: `uncensor_archives_for_guid` opens nothing, so this stays true outside the view too.
            let found = crate::mods::uncensor_archives_for_guid(game, &guid);
            if found.is_empty() { unknown.push(guid); continue; }
            for path in found { if !needed.contains(&path) { needed.push(path); added = true; } }
        }
        if added {
            view = crate::gamefs::NarrowMods::new(game, &needed, &keys);
            count = view.len();
            crate::gamefs::set_narrow_mods(Some(view));
            set_view_pack_ids();
        }
        eprintln!("ok-extract: original card sees {count} archive(s) of mods/ besides the shared mods ({:.0} ms)", t.elapsed().as_secs_f64() * 1000.0);
        for guid in &unknown {
            // Both sides, on purpose: UE's log takes only the registered callback (eprintln! is silent there), and
            // the CLI registers none (ffi_log is silent here). AGENTS.md: a diagnosis both sides need is written twice.
            let line = format!("ok-extract: nothing installed declares the UncensorSelector part {guid:?}, so this card \
                opens with the default body -- the original does the same (its BodyDictionary is case-sensitive)");
            eprintln!("{line}");
            crate::ffi::ffi_log(0, &line);
        }
    }
    struct NarrowGuard;
    impl Drop for NarrowGuard { fn drop(&mut self) { crate::gamefs::set_narrow_mods(None); } }
    let _narrow = NarrowGuard;
    crate::looks::step("uncensor");
    let result = f();
    // **The gate's own reading, one fixed line per open.** `outside` has to be 0: it counts the archives this card's
    // open asked for that it does not name, that are not beside it and are not shared mods -- the walk, in whatever
    // shape it comes back next. `Tools/tests/open_all_cards.lua` reads this per card, and one card above 0 in 9,500
    // is a failure (2026-12-17).
    let (opened, outside) = crate::gamefs::archives_opened();
    let line = format!("OKOPEN archives read={opened} outside={outside}");
    // profile::line writes both sides itself (stderr and the registered callback): a second ffi_log here
    // printed the line twice in the game's log.
    crate::profile::line(line);
    drop(_narrow);
    drop(_guard);
    crate::gamefs::set_fallback(Vec::new());
    result
}

/// The pack ids memos of the mods tree key on, from the current fallback (and narrow view).
fn set_view_pack_ids() {
    let fb = crate::gamefs::fallback_identity();
    let fb_id = if fb.is_empty() { String::new() } else { format!("fallback:{}", hex(&hash16(fb.as_bytes()))) };
    *MOUNTED_PACK.lock().unwrap_or_else(|e| e.into_inner()) = fb_id.clone();
    *MOUNTED_PACK_MODS.lock().unwrap_or_else(|e| e.into_inner()) = fb_id;
}

/// The GUIDs an original card names: its sideloader resolve list and its UncensorSelector choices.
fn card_wanted_guids(card: &Path) -> std::collections::HashSet<String> {
    let Ok(info) = crate::card::parse_card(card) else { return Default::default() };
    let mut wanted: std::collections::HashSet<String> = info.resolves.iter().map(|r| r.mod_id.clone()).filter(|g| !g.is_empty()).collect();
    wanted.extend([&info.body_guid, &info.penis_guid, &info.balls_guid].into_iter().flatten().filter(|g| !g.is_empty()).cloned());
    wanted
}

/// The UncensorSelector body/penis/balls GUIDs an original card names (not the mosaic defaults).
fn card_uncensor_guids(card: &Path) -> Vec<String> {
    let Ok(info) = crate::card::parse_card(card) else { return Vec::new() };
    [&info.body_guid, &info.penis_guid, &info.balls_guid].into_iter().flatten().map(|g| g.trim().to_owned())
        .filter(|g| !g.is_empty() && !matches!(g.as_str(), "Default.Body.Female" | "Default.Body.Male") && !crate::mods::mosaic_uncensor(g, ""))
        .collect()
}

/// The game's zipmods an original card names by GUID (sideloader resolve list, uncensor choices).
/// **Where the player's game is, when nobody has said.** A package carries no game directory, so a card opened from
/// one has no `mods/` to draw from: 拾光 came out with 26 parts and the original's default brown hair, and seven mods
/// were called missing although five of them were installed on that very machine (2026-12-17). Nothing here searches
/// a disk; each step asks a place that already knows:
///
/// 1. **The card's own folder.** A card under `<game>/UserData/chara/...` names its game by where it sits.
/// 2. **The index's `meta.mods_dir`.** The library was built from an installation; if that folder is still there,
///    that is the game. (On the machine that built the package this is the builder's path -- it only answers when
///    the same path exists here, which is the case the user hits when they open the package on that machine.)
///
/// The registry is **not** a third step: Illusion's `HKCU\Software\illusion\<game>` holds the Unity player's screen
/// settings and nothing else -- no install path (checked on this machine, 2026-12-17). Returns the game directory
/// and which step found it, for the line the reader shows.
///
/// `current` is the folder the settings name now. A folder that is a real installation is left alone and `None` comes
/// back: there is nothing to find. A folder that is **not** one -- gone, moved, or wrong in the first place (the
/// settings once held `E:/OpenKoikatsu`, this checkout, because an earlier rule here accepted `UserData` + `mods`) --
/// counts as nothing set, so the search runs and the answer replaces it. The caller writes what comes back, so a bad
/// setting is not permanent. **A folder the user named themselves is replaced too when it is not an installation**;
/// pointing the reader at a bare `mods/` tree, which the CLI accepts, is therefore not kept here.
pub fn discover_installation(card: Option<&Path>, lib: &Path, current: Option<&Path>)
    -> Option<(PathBuf, &'static str)> {
    // **`abdata` is what makes a folder an installation**, and `UserData` beside it (the same test as
    // `FKKLocalMods::Build`). `UserData` + `mods` without `abdata` is not enough: this very checkout has both, so a card
    // kept in `ref/png/` was answered with `E:/OpenKoikatsu`, that went into the settings, and every card opened after it
    // looked for its zipmods in a tree that has none -- 拾光 came out with the same 26 parts the fix was meant to cure
    // (2026-12-17).
    let is_game = |dir: &Path| dir.join("abdata").is_dir() && dir.join("UserData").is_dir();
    if let Some(set) = current {
        if !set.as_os_str().is_empty() && is_game(set) { return None; }
    }
    if let Some(card) = card {
        for dir in card.ancestors().skip(1) {
            if is_game(dir) { return Some((dir.to_path_buf(), "the card's own folder")); }
        }
    }
    let built_from = crate::modsindex::open(lib)?.built_from().to_owned();
    if built_from.is_empty() { return None; }
    let mods = PathBuf::from(&built_from);
    let game = mods.parent()?;
    if mods.is_dir() && is_game(game) {
        return Some((game.to_path_buf(), "the folder the mod index was built from"));
    }
    None
}

/// **`OK_DIAG=1`: the head's own mesh names, when her head comes from a third-party mod** (2026-12-17). A mod head
/// may carry the hair in the head model itself, and then `hair=0 acc_hair=0` is the right reading of a character who
/// is not bald -- the only way to tell is to look at what the head is made of. Empty when the card's head is the
/// original's (no resolve row for the head property), which is most cards: this is a diagnosis, not a column.
fn head_mesh_line(card: &Path, s: &crate::session::OkSession) -> Option<String> {
    if std::env::var_os("OK_DIAG").is_none_or(|v| v.is_empty()) { return None; }
    let info = crate::card::parse_card(card).ok()?;
    let head = info.resolves.iter().find(|r| r.property == "headId" || (r.category_no == 100 && r.property.contains("head")))?;
    let meshes: Vec<&str> = s.parts.iter().filter(|p| p.render_visible && p.role == "head").map(|p| p.name.as_str()).collect();
    Some(format!("OKHEADMESH\t{}\tguid={}\tslot={}\tmeshes={}", card.display(), head.mod_id, head.slot, meshes.join(",")))
}

/// **One line per open for the whole-collection walk** (the coordinator, 2026-12-17): what this open actually drew.
///
/// `hair` is `hair-check`'s own count and `acc_hair` the visible accessories whose name says they are hair -- a card
/// that wears its hair as an accessory reads `hair=0` while the reader draws hair, and the walk must tell that from a
/// bald card. `absent` is what the user is shown (every id this open could not place, less the ids that are not mods
/// to go and find: a StripAll-ed legacy id, an UncensorSelector part); `body_default=1` means she named a body nobody
/// has, which the original draws with the default body too. `s` is `None` when the card did not open at all, and only
/// then are the counts zero.
fn parts_reading(game: &Path, card: &Path, outfit: Option<i32>, s: Option<&crate::session::OkSession>, hair: usize,
    seconds: f64) -> String {
    let outfit = outfit.map(|n| format!("\toutfit={n}")).unwrap_or_default();
    let Some(s) = s else {
        return format!("OKPARTS\t{}{outfit}\thead=0\tbody=0\thead_loaded=0\tbody_loaded=0\thair=0\tacc_hair=0\tparts=0\t\
            seconds={seconds:.2}\tabsent=\tbody_default=0", card.display());
    };
    let visible = |role: &str| u8::from(s.parts.iter().any(|p| p.render_visible && p.role == role));
    // **`head=0` has two very different meanings**, and a walk that cannot tell them apart calls both a failed open:
    // the original head/body is not there at all, or it is there and hidden -- which is what a card does when a mod
    // draws its own head or body and turns the original's off. `head_loaded`/`body_loaded` count the parts of that
    // role whatever their visibility, so `head=0 head_loaded=3` reads "hidden, on purpose" and `head=0 head_loaded=0`
    // reads
    // "this open produced no head" (2026-12-17, the walk's first failing card: parts=40, 12 hair parts, nothing
    // missing, head=0 body=0).
    let all = |role: &str| s.parts.iter().filter(|p| p.role == role).count();
    // Her hair worn as accessories. **Not by the word "hair" alone**: `Ltsuki_Maki`'s hair accessory is called
    // `ch0006_co0008_head`, so a name test read her as bald while the reader drew her hair (2026-12-17). The
    // HairDeck's own rule -- an accessory that is not one of the accessories that are not hair -- is the one the
    // reader goes by, so use it, and keep the name test for what it still catches.
    let by_name = |p: &&crate::session::SessionPart| std::iter::once(&p.name).chain(p.source_renderer_names.iter())
        .any(|n| n.to_ascii_lowercase().contains("hair"));
    let deck: std::collections::HashSet<usize> = crate::portable::hairdeck::visible_hair_parts(s).into_iter().collect();
    let acc_hair = s.parts.iter().enumerate()
        .filter(|(i, p)| p.render_visible && p.role == "accessory" && (deck.contains(i) || by_name(&p)))
        .count();
    let body_default = u8::from(!card_uncensor_guids(card).is_empty() && !card_body_replaced());
    let mut absent: Vec<String> = crate::modsindex::unanswered_guids().into_iter()
        .filter(|g| matches!(crate::modsindex::classify(game, g), crate::modsindex::Unplaced::Missing))
        .collect();
    absent.sort();
    absent.dedup();
    format!("OKPARTS\t{}{outfit}\thead={}\tbody={}\thead_loaded={}\tbody_loaded={}\thair={hair}\tacc_hair={acc_hair}\t\
        parts={}\tseconds={seconds:.2}\tabsent={}\tbody_default={body_default}\thidden_by={}\ttoo_small={}",
        card.display(), visible("head"), visible("body"), all("head"), all("body"),
        s.parts.iter().filter(|p| p.render_visible).count(), absent.join(";"), hidden_by(),
        // The parts a count cannot see: drawn in every reading, under a tenth of a millimetre across, culled at
        // every distance. Anything above 0 is a card to look at by eye (placement.rs, the coordinator 2026-12-17).
        crate::placement::tiny_visible_parts(&s.parts))
}

/// Where this installation's `<migrationInfo>` will send the GUIDs a card names -- **only the targets**, never the
/// card's own GUIDs, because the set a card names is itself a question an OK card records and adding to it breaks
/// every such card (see `card_zipmods`). Pure, so the rule can be pinned without an installation -- above all the
/// **negative** half: a card that names nothing migrated adds nothing at all.
fn migration_targets(
    wanted: &std::collections::HashSet<String>,
    entries_for: impl Fn(&str) -> Vec<crate::mods::MigrationEntry>,
) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    for guid in wanted.iter() {
        for m in entries_for(guid) {
            let target = m.guid_new.trim();
            // A blank `guidNew` in a manifest already reads as that manifest's own GUID (`Manifest.cs:162-165`,
            // `mods::migration_entries_from_zipmod`); one still empty here has no manifest GUID and migrates nothing.
            if !target.is_empty() && !wanted.contains(target) { out.insert(target.to_owned()); }
        }
    }
    out
}

pub fn card_zipmods(game: &Path, card: &Path) -> Vec<PathBuf> {
    // Every outfit first, from one read: the questions below and the open itself take outfit 0 from it.
    // (Her head and body alone, looks.rs: one open of one outfit, whose clothes are not made.)
    if !crate::looks::only_her() && crate::profile::var("OK_COMPAT_VIEW").as_deref() != Ok("0") && crate::okstrict::active().is_none() && std::env::var_os("OK_OUTFITS_ONE_BY_ONE").is_none() {
        let _ = crate::card::parse_card_all_outfits(card);
    }
    let wanted = card_wanted_guids(card);
    // **A card that names no GUID at all still needs a view**, and it is the card that needs it most. Returning
    // early here was the whole of the bug behind "old cards lost their hair, clothes and accessories": the two
    // sections below put the archives that a *migration* and a *compatibility resolve* will choose into the view,
    // and both were unreachable for exactly the cards whose slots carry a bare id and no GUID. The reader then
    // refused every archive the resolve named -- 11 of them on `RWBY - YangXiaoLong` (`[dak] Dak Hair v3.1`,
    // `[Nyako]Bronya Star-rail` among them), and she came out with the game's **default** back hair over a card
    // that asks for `cf_hair_b_113_*`. Not as a hole: as a complete-looking character, which is why it went
    // unnoticed (product reading, StudioPhoto1218a, 2026-12-18).
    // Only the question below is skipped when the set is empty, and it is skipped rather than asked with an empty
    // set on purpose: that question is one an OK card records (`okstrict`/`tree_answers`), so asking a different
    // one would make every OK card that names a mod stop opening.
    // `OK_EMPTY_VIEW_SHORTCUT=1` puts the early return back, which is how the before/after is measured with one
    // build on one entry -- and is the reverse test for the gate below: with it set, a card that names no GUID must
    // lose those parts again.
    crate::looks::step("z.wanted");
    let no_named_guids = wanted.is_empty();
    if no_named_guids && crate::profile::var("OK_EMPTY_VIEW_SHORTCUT").as_deref() == Ok("1") { return Vec::new(); }
    // **Where a migration will send a slot has to be in the view too.** `<migrationInfo>` rewrites a legacy GUID to
    // a new one *inside* the open (`mods::apply_guid_migrations`), long after this view is fixed, so the archive
    // that holds the new id was "not named by this card" and the gate refused to open it: the migration fired, the
    // catalogue it then asked was empty, and the slot came out missing anyway (2026-12-17, `Djeeta`'s skirt --
    // `native Migrate nashi.SkirtWithPetticoat_djeeta:5199471 -> nashi.SkirtWithPetticoat:792` followed by
    // `refused to open [nashi]Skirt v4.1.zipmod`). Point queries against the index, never a walk; the reported
    // `named=`/`missing=` counts stay the card's own list, because these GUIDs are ours, not the card's.
    //
    // `OK_MIGRATE_VIEW=0` leaves the view as it was, which is how the before/after is measured and how the test
    // below shows the gate really is what blocks the archive.
    // **The question put to `find_guids` stays the card's own GUIDs, exactly.** That set *is* a question an OK card
    // records (`okstrict`/`tree_answers`), so asking it with one more GUID is a question no existing card has an
    // answer for, and every OK card that names a mod stops opening with `okLt guids ...` -- the same trap as the
    // uncensor GUIDs on 2026-11-19, which I walked straight back into (caught by
    // `appearance::properties` opening `StreetHeroines/klara.png`, 2026-12-17). The migration targets are therefore
    // fetched **beside** it, by a point query against the index, which records nothing.
    let found = if no_named_guids { Default::default() }
        else { crate::mods::find_guids(&game.join("mods"), Some(&wanted)) };
    crate::looks::step("z.guids");
    // **The reading, printed by the program.** Scraped off the other log lines it came out wrong: only the ids with
    // no answer are mentioned there, so a card that names 40 and places 37 reads as "names 3, misses 3" (the KK1
    // table of 2026-12-17 said every card named 0-3). The counts are the card's own resolve list plus the
    // UncensorSelector ids, deduplicated, and they are said on both sides (UE's log takes only the callback; the
    // CLI registers none).
    // An UncensorSelector id is not a zipmod GUID and is never placed by `find_guids`: it is answered by the shared
    // uncensor packs or by `uncensor_archives_for_guid`. Counted as missing it made this very line lie on its first
    // run -- `SAC.gash2` was listed as "not in this installation" in the same log that says
    // `uncensor body guid=SAC.gash2 <- chara/oo_base_sacgash2.unity3d` (2026-12-17). They are said apart.
    let uncensor = card_uncensor_guids(card);
    crate::looks::step("z.uncensor");
    let mut missing: Vec<&str> = wanted.iter()
        .filter(|g| !found.contains_key(g.as_str()) && !uncensor.iter().any(|u| u == *g)).map(String::as_str).collect();
    let mut parts: Vec<&str> = wanted.iter()
        .filter(|g| !found.contains_key(g.as_str()) && uncensor.iter().any(|u| u == *g)).map(String::as_str).collect();
    missing.sort_unstable();
    parts.sort_unstable();
    let line = format!("OKCARD mods named={} placed={} missing={}{}{}", wanted.len(), found.len(), missing.len(),
        if missing.is_empty() { String::new() } else { format!(" -- not in this installation: {}", missing.join(" ")) },
        if parts.is_empty() { String::new() } else {
            format!("; UncensorSelector id(s) answered elsewhere, not by this lookup: {}", parts.join(" ")) });
    // profile::line writes both sides itself (stderr and the registered callback): a second ffi_log here
    // printed the line twice in the game's log.
    crate::profile::line(line);
    let mut zips: Vec<PathBuf> = found.into_values().collect();
    // **Where a migration will send a slot, fetched beside the question above.** `<migrationInfo>` rewrites a GUID
    // *inside* the open (`mods::apply_guid_migrations`), long after this view is fixed, so the archive holding the
    // new id was "not named by this card" and the gate refused it: the migration fired, the catalogue it then asked
    // was empty, and the slot came out missing anyway (2026-12-17, `Djeeta`'s skirt -- `native Migrate
    // nashi.SkirtWithPetticoat_djeeta:5199471 -> nashi.SkirtWithPetticoat:792` followed by `refused to open
    // [nashi]Skirt v4.1.zipmod`). Point queries against the index, which record nothing and leave the question above
    // untouched; `named=`/`missing=` above stay the card's own list, because these GUIDs are ours, not the card's.
    // `OK_MIGRATE_VIEW=0` leaves the view as it was, which is how the before/after was measured.
    if crate::profile::var("OK_MIGRATE_VIEW").as_deref() != Ok("0") && crate::okstrict::active().is_none() {
        let mods = game.join("mods");
        for target in migration_targets(&wanted, |g| crate::modsindex::migration_entries(&mods, g)) {
            if let Some(p) = crate::modsindex::guid_archive(&mods, &target) { zips.push(p); }
        }
    }
    crate::looks::step("z.migrate");
    // **Where a bare id will be resolved to, fetched the same way.** `CompatibilityResolve` picks an installed mod
    // by category and id *inside* the open (`mods::apply_compatibility_resolve`), so that archive was likewise "not
    // named by this card". Without it the step makes things **worse** than no resolve at all: the clothes lookup
    // takes the resolve's GUID, `guid_path` finds no archive in the view, and its id fallback only runs when the
    // GUID is empty -- so the part is dropped instead of falling back. Measured 2026-12-17 on 20 cards with such an
    // id: 12 came out with FEWER parts (`RWBY - RubyRose` 41 -> 36) until this block existed.
    // `OK_COMPAT_VIEW=0` leaves the view as it was, which is how that before/after is measured.
    if crate::profile::var("OK_COMPAT_VIEW").as_deref() != Ok("0") && crate::okstrict::active().is_none() {
        // **The same answer the resolve step will use**, not a second copy of its conditions: one function decides
        // (`mods::compatibility_resolves`) and both read it, so the archive the step names is the archive the view
        // holds. Every outfit, because one view serves them all (a conversion opens each) and the clothes and
        // accessory ids differ per outfit.
        // One read and one PNG-dictionary decode for all of them (`card::parse_card_all_outfits` says what asking
        // outfit by outfit cost). `OK_OUTFITS_ONE_BY_ONE=1` asks them one at a time as before (the A/B, a way back).
        let infos = if std::env::var_os("OK_OUTFITS_ONE_BY_ONE").is_some() {
            let outfits = crate::card::parse_card_outfit(card, 0).map(|c| c.coordinate_count.max(1)).unwrap_or(1);
            (0..outfits as i32).filter_map(|outfit| crate::card::parse_card_outfit(card, outfit).ok()).collect()
        } else if crate::looks::only_her() {
            crate::card::parse_card(card).into_iter().collect()
        } else {
            crate::card::parse_card_all_outfits(card).unwrap_or_default()
        };
        crate::looks::step("z.infos");
        for info in infos {
            for (_, archive) in crate::mods::compatibility_resolves(game, &info) { zips.push(archive); }
        }
    }
    zips.sort();
    zips.dedup();
    zips
}

/// Bytes of an original card's own zipmods (card directory archives and the game zipmods it names).
pub fn card_zipmod_bytes(game: &Path, card: &Path) -> u64 {
    let _converting = FlagUp::new(&CONVERTING_CARD);	// the zipmods its ids without a GUID come from are its own as well
    let mut total = 0;
    if let Some(dir) = card.parent() {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_ascii_lowercase();
            if n.ends_with(".zipmod") || n.ends_with(".zip") { total += e.metadata().map(|m| m.len()).unwrap_or(0); }
        }
    }
    if !game.as_os_str().is_empty() && game.is_dir() {
        total += card_zipmods(game, card).iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum::<u64>();
    }
    total
}

/// **Three outcomes, because this rule has a premise that can fail.** The denominator is "the original
/// card plus the zipmods it names", which only answers "did the conversion bloat" while that material is
/// actually here: `card_zipmod_bytes` counts only zipmods **this machine has**. Measured 2026-12-12: six KKS
/// cards (library covers them, every zipmod installed) came out at 6.3%-23.5% of denominators of 72-891 MB,
/// while 11 of 12 KK compat cards "exceeded" a denominator of ~3 MB -- their mods are not installed here, so
/// the denominator collapsed rather than the card growing. A two-outcome gate has to call that FAIL, which
/// says "this card is broken" about a machine's mod folder. So when a named zipmod is missing the verdict is
/// **Unevaluated**: not a pass, not a failure (Docs/PAIN_POINTS_IMPL_1_4_5_9_20261207.md SSAR159).
pub enum SizeVerdict {
    /// Sources were complete and the card is within the rule.
    Pass(String),
    /// The premise failed: some of the material the denominator names is not on this machine.
    Unevaluated(String),
    /// Sources were complete and the card is over the limit.
    TooBig(String),
}
impl SizeVerdict {
    pub fn message(&self) -> &str {
        match self { Self::Pass(m) | Self::Unevaluated(m) | Self::TooBig(m) => m }
    }
    pub fn is_too_big(&self) -> bool { matches!(self, Self::TooBig(_)) }
}

/// `check_ok_card_size` plus the premise: `absent` is how many zipmods the card names that this machine
/// lacks (`LAST_ABSENT_ZIPMODS`). Non-zero means the denominator is not the material this card was made
/// from, so no verdict is given on it.
pub fn check_ok_card_size_with_sources(original: u64, card: u64, pack: usize, zipmods: u64, absent: usize) -> SizeVerdict {
    if absent > 0 {
        return SizeVerdict::Unevaluated(format!(
            "not evaluated: {absent} zipmod(s) this card names are missing here, so \"the original card plus \
             its zipmods\" ({zipmods} bytes found) is not the material it was made from"));
    }
    match check_ok_card_size(original, card, pack, zipmods) {
        Ok(message) => SizeVerdict::Pass(message),
        Err(message) => SizeVerdict::TooBig(message),
    }
}

/// Size rule of an OK card: ≤ 110% of the original card when the library covers it; with a pack of
/// card-specific resources, ≤ the original card plus the zipmods it needed.
pub fn check_ok_card_size(original: u64, card: u64, pack: usize, zipmods: u64) -> Result<String, String> {
    if pack == 0 {
        let ratio = card as f64 / original.max(1) as f64;
        if ratio > 1.10 { return Err(format!("OK card is {:.1}% of the original (limit 110%)", ratio * 100.)); }
        Ok(format!("{:.1}% of the original", ratio * 100.))
    } else {
        let ratio = card as f64 / (original + zipmods).max(1) as f64;
        if ratio > 1.0 { return Err(format!("OK card is {:.1}% of the original card plus its zipmods (limit 100%)", ratio * 100.)); }
        Ok(format!("{:.1}% of the original card plus its zipmods ({} bytes)", ratio * 100., zipmods))
    }
}

/// Where a conversion's bytes belong. **A conversion that fails its size rule must not leave something
/// that looks like a finished product**: on this machine c12 came out at 115.2% of the card plus its
/// zipmods, the run exited 1 -- and the file it had already written sat at the asked-for path, where
/// opening it says only `this is an original card`, because an APNG without `okLc` is indistinguishable
/// from one (2026-12-12, Docs/ERROR_LOG.md). The bytes are still written, under a name that cannot be
/// mistaken for a card, so a refused run stays inspectable without leaving a plausible product.
pub fn conversion_output_path(out: &Path, passed: bool) -> std::path::PathBuf {
    if passed { return out.to_path_buf(); }
    let mut name = out.file_name().unwrap_or_default().to_os_string();
    name.push(".refused-not-a-card");
    out.with_file_name(name)
}

/// **A card just made, opened from itself alone before it is called made** (2026-12-23): `strict-check` in a process of its own, where
/// nothing the conversion kept in memory can answer. KK_103523 was reported as converted and lacked two answers its open asks for.
/// A child that opens through her parents' cards is not one card, and is checked where she is made. `OK_CONVERT_UNCHECKED=1`: not done.
pub fn check_made_card(lib: &Path, out: &Path, bytes: &[u8]) -> Result<(), String> {
    if std::env::var_os("OK_CONVERT_UNCHECKED").is_some() || crate::breed::is_dependent(bytes) { return Ok(()); }
    let mut name = std::ffi::OsString::from(format!(".okcheck-{}-", std::process::id()));
    name.push(out.file_name().unwrap_or_default());
    let temp = TempCard(out.with_file_name(name));
    std::fs::write(&temp.0, bytes).map_err(|e| format!("{}: {e}", temp.0.display()))?;
    let run = std::process::Command::new(ok_extract_exe(lib)?).arg("X:/NoGame").arg("--oklib").arg("strict-check").arg(lib).arg(&temp.0)
        .stderr(std::process::Stdio::null()).output().map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&run.stdout);
    if text.lines().any(|l| l.starts_with("OKSTRICT ok")) { return Ok(()); }
    let why: String = text.lines().find(|l| l.starts_with("OKSTRICT")).unwrap_or("strict-check said nothing").chars().take(1500).collect();
    Err(format!("the card made does not open from itself: {why}"))
}

/// An original card as an OK card: the library plus the card's zipmods, everything the library lacks
/// recorded into the card's pack. (digest, parts, OK card bytes, pack bytes).
/// Bytes of the zipmods the last `make_ok_card` took in although the card does not name them.
pub static LAST_UNNAMED_ZIPMOD_BYTES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// File names of the zipmods the last `make_ok_card` needed but could not find (its OK card lacks their parts).
pub static LAST_ABSENT_ZIPMODS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

pub fn make_ok_card(lib: &Path, game: &Path, card: &Path) -> Result<(String, usize, Vec<u8>, usize), String> {
    make_ok_card_for_outfit(lib, game, card, 0)
}
fn make_ok_card_for_outfit(lib: &Path, game: &Path, card: &Path, outfit: i32) -> Result<(String, usize, Vec<u8>, usize), String> {
    let original = std::fs::read(card).map_err(|e| e.to_string())?;
    if is_library_card(card) { return Err(format!("{} is already an OK card", card.display())); }
    let outfits = crate::tree_answers::outfit_count(&original) as i32;
    if outfit < 0 || outfit >= outfits { return Err(format!("{}: outfit {outfit} of {outfits}", card.display())); }
    let _converting = FlagUp::new(&CONVERTING_CARD);
    LAST_ABSENT_ZIPMODS.lock().unwrap().clear();
    LAST_UNNAMED_ZIPMOD_BYTES.store(0, Ordering::Relaxed);
    // The slots this card's opens ask for and get nothing for, reported with the card (outfit_gaps.rs): one card's
    // rows must not be read as the next card's.
    crate::outfit_gaps::clear_empty_slots();
    let work = lib.join("work").join(format!("convert_{}", std::process::id()));
    let (profile, clock) = (std::env::var_os("OK_PROFILE").is_some(), std::time::Instant::now());
    let lap = |what: &str| if profile { eprintln!("OKPROFILE convert {what} at {:.2}s", clock.elapsed().as_secs_f64()); };
    // One pass (okstrict.rs, "Converting"): every saved outfit is opened once, the tree's answers recorded (okLt), the
    // third-party data the library holds copied and what only the zipmods hold recorded from them (okLc).
    let convert = |extra: &[PathBuf]| with_zipmods_and(lib, game, card, extra, || {
        let store = active().ok_or("library not active")?;
        store.forget_models();
        store.clear_missing();
        begin_card_pack(&work)?;
        crate::tree_answers::begin(lib);
        let strict = crate::okstrict::Strict::converting();
        // Every conversion is a view of its own (the card's zipmods join the library's tree): memos keyed by the view
        // (the tree's zip list and GUID index among them) must not answer the next card of the same worker with this
        // one's tree (小绯雪 converted after Denia lost its own zipmod's GUID, and with it its clothes).
        //
        // The name is what the tree holds, not a counter: `fallback_identity` is every archive's path, size and time
        // plus each card directory's listing, which is what "the tree" means here, so two cards with the same tree
        // share those memos while a card that brings a zipmod of its own gets a different tree and a different view.
        // A scene's cards are the first case (they bring no zipmods), and each was paying the tree's own warm-up
        // again: ~0.5 s of reading the ramp zipmod (material_editor.rs) and ~0.5 s of the mods catalog (list.rs),
        // neither of which has anything to do with the card. The counter kept the correctness fix and threw that
        // away; the content keeps both. OK_CONVERT_VIEW_COUNTER=1 goes back to the counter.
        // Regression gate for this (the bug above is not something a strict open reports): Tools/ok_convert_order_check.lua.
        static CONVERSIONS: AtomicU64 = AtomicU64::new(0);
        let counter = || format!("converting-{}-{}", std::process::id(), CONVERSIONS.fetch_add(1, Ordering::Relaxed));
        let tree = crate::gamefs::fallback_identity();
        // An empty identity describes nothing (it is given up on outside an open), and every card sharing one name
        // is exactly the bug above, so that case keeps the counter.
        let view = if tree.is_empty() || std::env::var_os("OK_CONVERT_VIEW_COUNTER").is_some() { counter() } else {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            tree.hash(&mut hasher);
            format!("converting-tree-{:016x}", hasher.finish())
        };
        let scope = PackScope { overlay: crate::gamefs::process_overlay().ok_or("no recording overlay")?,
            store: store.pack.read().unwrap().clone(), identity: view.clone(), mods_identity: view,
            fallback_used: AtomicBool::new(false), pool: std::sync::OnceLock::new(), tree: None, tree_identity: String::new(), strict: Some(strict.clone()) };
        let mount = mount_scope(scope);
        // OK_GUID_DOUBLES=1: every GUID two or more archives declare, for which this conversion would take another archive than
        // the installation has it (`modsindex::guid_doubles`), whether this card names it or not.
        if std::env::var_os("OK_GUID_DOUBLES").is_some() {
            for (guid, right, taken, now) in crate::modsindex::guid_doubles(&lib.join("mods")) {
                eprintln!("OKDOUBLE\t{guid}\t{}\t{}\t{}", right.display(), taken.map_or("-".into(), |p| p.display().to_string()), now.map_or("-".into(), |p| p.display().to_string()));
            }
        }
        let mut first = None;
        let mut failed = Vec::new();
        let read_only = std::env::var("OK_CONVERT_READ_ONLY").as_deref() == Ok("1");
        lap("setup");
        // A card with ids no GUID stands beside, which a mod answers (mods.rs `apply_compatibility_resolve`): programs before
        // 2026-12-23 do not read that answer and ask for the bare id instead. Opened their way too, before the real opens, so the
        // card has what they ask and opens there as it always did, without those parts. `OK_COMPAT_NO_OLDER=1`: not done.
        if std::env::var_os("OK_COMPAT_NO_OLDER").is_none() && crate::card::parse_card_all_outfits(card).unwrap_or_default().iter()
            .any(|info| !crate::mods::compatibility_resolves(lib, info).is_empty()) {
            let _older = FlagUp::new(&IDS_UNRESOLVED);
            for o in 0..outfits {
                if let Err(e) = crate::session::open(lib, Some(card), o) { failed.push(format!("outfit {o} (older programs): {e}")); }
                for states in CLOTHES_STATE_VARIANTS {
                    let _states = crate::unity::request_clothes_states(states);
                    let _variant = crate::StateVariantScope::begin();
                    if let Err(e) = crate::session::open(lib, Some(card), o).map(|_| ()) { if e != crate::STATE_VARIANT_READ { failed.push(format!("outfit {o} (older programs) clothes {states:?}: {e}")); } }
                }
            }
            lap("older programs");
        }
        for o in 0..outfits {
            let t = std::time::Instant::now();
            // (only outfit 0's session is the card's digest; the others are opened for what they read)
            crate::okstrict::set_read_only(o > 0 && read_only);
            let opened = if o == 0 { session_hash_outfit(lib, card, o).map(|d| first = Some(d)) } else { crate::session::open(lib, Some(card), o).map(|_| ()) };
            crate::okstrict::set_read_only(false);
            if let Err(e) = opened { failed.push(format!("outfit {o}: {e}")); }
            // The other garment states the game and the card reader show (CLOTHES_STATE_VARIANTS): only read. What
            // reads the same in every state (hair, accessories) the outfit's own open above read (state_variant_open).
            for states in CLOTHES_STATE_VARIANTS {
                let _states = crate::unity::request_clothes_states(states);
                let _variant = crate::StateVariantScope::begin();
                crate::okstrict::set_read_only(read_only);
                let opened = crate::session::open(lib, Some(card), o);
                crate::okstrict::set_read_only(false);
                if let Err(e) = opened.map(|_| ()).or_else(|e| if e == crate::STATE_VARIANT_READ { Ok(()) } else { Err(e) }) { failed.push(format!("outfit {o} clothes {states:?}: {e}")); }
            }
            if profile { eprintln!("OKPROFILE convert outfit {o} {:.2}s", t.elapsed().as_secs_f64()); }
        }
        // An OK Studio eyes pattern that shows a gag eye builds that head object (cf_O_gag_eye_00..02), which no
        // ordinary open does: its rig reads the card's own head (a mod head's skeleton). Once per gag object, after
        // the outfits (the digest open is done), only read; the eye sets' textures are the base library's.
        for set in gag_eye_sets(lib) {
            let _status = crate::studio_status::request(crate::studio_status::StatusOverride { eyes_ptn: Some(set), ..Default::default() });
            crate::okstrict::set_read_only(read_only);
            let opened = crate::session::open(lib, Some(card), 0);
            crate::okstrict::set_read_only(false);
            if let Err(e) = opened { failed.push(format!("eyes pattern {set}: {e}")); }
        }
        lap("gag eyes");
        drop(mount);
        let answers = crate::tree_answers::end();
        lap("opens");
        let pack = take_card_pack();
        lap("answers+take");
        let models: Vec<String> = store.touched().iter().map(id_hex).collect();
        Ok::<_, String>((first, failed, strict.gaps(), strict.take_additions(), answers, pack, models))
    });
    // A card saved without sideloader resolve data for an item names no zipmod for it; the game finds it by id in the
    // installed mods, and the conversion (which reads only the zipmods the card names) finds a gap. The zipmods those
    // gaps name are added and the card converted again: exactly those, never a scan of the mods directory.
    let root = zipmod_source(game).0;
    let mut extra: Vec<PathBuf> = Vec::new();
    let made = loop {
        // Nothing an earlier open or retry in this process kept may stand in for this pack's reads.
        crate::unity::release_bundle_caches();
        crate::clear_entry_memo();
        let made = convert(&extra);
        let _ = std::fs::remove_dir_all(&work);
        let made = made?;
        let keys = gap_zipmods(&made.2);
        let mut absent: Vec<String> = keys.iter().filter(|k| crate::gamefs::resolve_mod_archive(&root, k).is_none()
            && !card.parent().is_some_and(|d| k.rsplit('/').next().is_some_and(|n| d.join(n).is_file())))
            .filter_map(|k| k.rsplit('/').next().map(str::to_owned)).collect();
        absent.sort();
        absent.dedup();
        LAST_ABSENT_ZIPMODS.lock().unwrap().clone_from(&absent);
        let mut unnamed: Vec<PathBuf> = keys.iter().filter_map(|k| crate::gamefs::resolve_mod_archive(&root, k)).filter(|p| !extra.contains(p)).collect();
        unnamed.sort();
        unnamed.dedup();
        if unnamed.is_empty() || extra.len() > 64 { break made; }
        eprintln!("ok-extract: {} uses {} zipmod(s) it does not name: {:?}", card.display(), unnamed.len(), unnamed);
        extra.extend(unnamed);
    };
    LAST_UNNAMED_ZIPMOD_BYTES.store(extra.iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum(), Ordering::Relaxed);
    let (first, failed, gaps, adds, answers, pack, models) = made;
    // What only zipmods this machine does not have could serve becomes a part the card goes without (the open read
    // nothing there and built the character without it: the body and everything else still show), recorded in the
    // card (okAb) so its strict open accepts exactly those. Any other gap still fails the conversion.
    let (absent_gaps, gaps): (Vec<String>, Vec<String>) = gaps.into_iter().partition(|g| absent_zipmod_gap(g, &root, card));
    if !gaps.is_empty() { return Err(crate::okstrict::failure(card, &gaps)); }
    if !absent_gaps.is_empty() {
        eprintln!("ok-extract: {}: converted without {} part(s) whose zipmods this machine lacks: {}", card.display(), absent_gaps.len(),
            absent_gaps.iter().take(8).map(String::as_str).collect::<Vec<_>>().join("; "));
    }
    if !failed.is_empty() { return Err(failed.join(" | ")); }
    let (digest, parts, _) = first.ok_or("outfit 0 did not open")?;
    // The pack is put together once (recorded, then what the library supplied) and encoded once.
    let mut pack = pack?.unwrap_or_else(|| CardPack { version: CARD_PACK_VERSION, index: Default::default(), records: Vec::new() });
    merge_additions(&mut pack, adds);
    lap("merge");
    let empty = pack.records.is_empty() && pack.index.files.is_empty() && pack.index.dirs.is_empty() && pack.index.zips.is_empty();
    let pack = if empty { None } else { Some(encode_card_pack(&pack)?) };
    lap("encode");
    let payload = serde_json::to_vec(&serde_json::json!({"format":"oklib-card","version":1,"digest":digest,"parts":parts,"models":models})).unwrap();
    let bytes = library_card_with_pack(&original, &payload, pack.as_deref())?;
    let bytes = crate::tree_answers::with_answers(&bytes, &answers?)?;
    let bytes = if absent_gaps.is_empty() { bytes } else { crate::tree_answers::with_chunk(&bytes, ABSENT_CHUNK, absent_gaps.join("\n").as_bytes())? };
    // Mods that read original plugin data (KKEx) make their okMx sections now (okmods.rs, the kkex hook).
    let bytes = crate::okmods::with_kkex_mods(&original, bytes)?;
    lap("card");
    Ok((digest, parts, bytes, pack.map_or(0, |p| p.len())))
}

/// The parts an OK card was converted without (`okAb`: its strict open's gaps, one a line, that only zipmods the
/// converting machine lacked could have served). Its strict open accepts these and no others.
pub const ABSENT_CHUNK: &[u8; 4] = b"okAb";

/// The gaps an OK card was converted without (its `okAb` chunk).
pub fn absent_parts(card_bytes: &[u8]) -> std::collections::HashSet<String> {
    png_chunk(card_bytes, ABSENT_CHUNK).map(|b| String::from_utf8_lossy(b).lines().map(str::to_owned).collect()).unwrap_or_default()
}

/// A conversion gap only zipmods this machine does not have could fill: every zipmod it names is neither under the mods
/// root nor beside the card. OK_STRICT_CONVERT=1: none is (a card lacking any zipmod fails to convert, as before).
fn absent_zipmod_gap(gap: &str, root: &Path, card: &Path) -> bool {
    if std::env::var_os("OK_STRICT_CONVERT").is_some() { return false; }
    let keys = gap_zipmods(&[gap.to_owned()]);
    !keys.is_empty() && keys.iter().all(|k| crate::gamefs::resolve_mod_archive(root, k).is_none()
        && !card.parent().is_some_and(|d| k.rsplit('/').next().is_some_and(|n| d.join(n).is_file())))
}

/// The OK card made to open from its own data and the shared resources only (okstrict.rs): its answers (`okLt`)
/// recorded, then every outfit opened in completing mode, what those opens read of third-party mods from the library
/// copied into its pack (`okLc`), then every outfit opened strictly from the result. Also a summary of what was added.
///
/// Each step runs in a process of its own (`seal-step`): a value an earlier open of the process kept (an entry memo,
/// a ramp, a parsed bundle) answers a later open without the reads that step must make, so answers went unrecorded
/// and library data uncopied, and a check in the same process passed a card a new process could not open.
pub fn seal_card(lib: &Path, card: &[u8]) -> Result<(Vec<u8>, String), String> { seal_card_with(lib, card, true) }

/// `seal_card`; `record_answers` false keeps the answers the card carries (it must have them): a card wearing another
/// card's outfit carries both cards' answers, and the shared library's tree cannot answer for the outfit's mods.
pub fn seal_card_with(lib: &Path, card: &[u8], record_answers: bool) -> Result<(Vec<u8>, String), String> {
    seal_card_mode(lib, card, if record_answers { Answers::Record } else { Answers::Keep }, false).map(|(b, s, _)| (b, s))
}

/// What the sealing's strict check saw, so the caller can write the card's `okLb` without opening it again:
/// the models those opens read from the library, and the digest of outfit 0 when it was among the outfits opened.
/// Empty when the check did not report (an older `ok-extract.exe` beside the library, or `OK_SEAL_NO_REPORT=1`):
/// the caller then falls back to opening the card itself, as before.
#[derive(Default)]
pub struct SealReport { pub models: Vec<String>, pub digest: Option<(String, usize)>, pub reported: bool }

/// `seal_card_with`, with that report. The strict check is asked for it only when `report` is set, so every other
/// caller pays exactly what it did before.
pub fn seal_card_reporting(lib: &Path, card: &[u8], record_answers: bool) -> Result<(Vec<u8>, String, SealReport), String> {
    seal_card_mode(lib, card, if record_answers { Answers::Record } else { Answers::Keep }, true)
}

/// `seal_card` for a card carrying answers that may not cover every question it asks (a bred child: her mix of her
/// parents asks what neither of them did): answers recorded from the shared library too, hers kept where both answer.
pub fn seal_card_adding_answers(lib: &Path, card: &[u8]) -> Result<(Vec<u8>, String), String> {
    seal_card_mode(lib, card, Answers::Add, false).map(|(b, s, _)| (b, s))
}
/// `seal_card_adding_answers` with the strict check's report (see `SealReport`).
pub fn seal_card_adding_answers_reporting(lib: &Path, card: &[u8]) -> Result<(Vec<u8>, String, SealReport), String> {
    seal_card_mode(lib, card, Answers::Add, true)
}

#[derive(Clone, Copy, PartialEq)]
enum Answers { Record, Keep, Add }

fn seal_card_mode(lib: &Path, card: &[u8], answers: Answers, report: bool) -> Result<(Vec<u8>, String, SealReport), String> {
    let report = report && std::env::var_os("OK_SEAL_NO_REPORT").is_none();
    static N: AtomicU64 = AtomicU64::new(0);
    let dir = lib.join("work");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let n = N.fetch_add(1, Ordering::Relaxed);
    let step_file = |step: &str| TempCard(dir.join(format!("seal_{}_{n}_{step}.png", std::process::id())));
    let (input, answered, sealed) = (step_file("in"), step_file("answers"), step_file("sealed"));
    // Keep writes the card straight to `answered`: an OK card is over a hundred megabytes, and the old path wrote it
    // to `input` and then copied that to `answered` for nothing (2026-11-23).
    std::fs::write(if answers == Answers::Keep { &answered.0 } else { &input.0 }, card)
        .map_err(|e| format!("{}: {e}", input.0.display()))?;
    let exe = ok_extract_exe(lib)?;
    // `progress`: where this step sits in the whole job (from, to) and what to call it. The step's own process
    // prints `OKPROGRESS <0..1> <label>` as it goes (open_outfits_reporting), and those land in that span, so the
    // reader's bar moves during the seconds this child runs instead of sitting still (Docs/OK_CLOTHES_CARD.md).
    let run_tracked = |args: &[&std::ffi::OsStr], progress: Option<(f32, f32, &str)>| -> Result<String, String> {
        use std::io::BufRead;
        let mut command = std::process::Command::new(&exe);
        // The narrowing travels to the step's own process, not through this one's environment (OnlyOutfitScope).
        if let Some(o) = only_outfit_here() { command.env(ONLY_OUTFIT, o.to_string()); }
        #[cfg(windows)] { use std::os::windows::process::CommandExt; command.creation_flags(0x0800_0000); } // no console window
        // The step's own name and base go up before the child starts: its first open is its slowest (a cold mount),
        // and without this the label would still say the previous step for a second or two.
        if let Some((from, _, name)) = progress { crate::progress::step(name, from); }
        // stdout is read line by line for the progress; stderr is dropped, as `output()` used to drop it.
        let mut child = command.arg("X:/NoGame").arg("--oklib").args(args)
            .stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null())
            .spawn().map_err(|e| e.to_string())?;
        let mut text = String::new();
        if let Some(out) = child.stdout.take() {
            for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                if let (Some(rest), Some((from, to, name))) = (line.strip_prefix("OKPROGRESS "), progress) {
                    let share = rest.split_whitespace().next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                    crate::progress::step(name, from + (to - from) * share.clamp(0.0, 1.0));
                    continue;
                }
                text.push_str(&line);
                text.push('\n');
            }
        }
        let status = child.wait().map_err(|e| e.to_string())?;
        if status.success() { Ok(text) } else { Err(text.lines().filter(|l| l.starts_with("OK")).collect::<Vec<_>>().join(" ")) }
    };
    let run = |args: &[&std::ffi::OsStr]| run_tracked(args, None);
    // With OK_PROFILE=1: one row per step that really ran, so a missing row means the step was skipped.
    let mut t = std::time::Instant::now();
    match answers {
        Answers::Record => { run(&["seal-step".as_ref(), lib.as_os_str(), "answers".as_ref(), input.0.as_os_str(), answered.0.as_os_str()])?; }
        Answers::Keep => {} // already written straight to `answered` above
        Answers::Add => {
            run(&["seal-step".as_ref(), lib.as_os_str(), "answers".as_ref(), input.0.as_os_str(), answered.0.as_os_str()])?;
            let fresh = std::fs::read(&answered.0).map_err(|e| e.to_string())?;
            let both = match png_chunk(&fresh, crate::tree_answers::CHUNK) { Some(table) => crate::tree_answers::merge(card, table)?, None => card.to_vec() };
            std::fs::write(&answered.0, both).map_err(|e| e.to_string())?;
        }
    }
    crate::profile_tick("seal: answers step", t);
    t = std::time::Instant::now();
    const COMPLETE: (f32, f32, &str) = (0.16, 0.62, "封裝：把卡片缺的共用資源複製進去");
    const CHECK: (f32, f32, &str) = (0.62, 0.97, "嚴格檢查：確認這張卡自己開得起來");
    let mut summary = run_tracked(&["seal-step".as_ref(), lib.as_os_str(), "complete".as_ref(), answered.0.as_os_str(), sealed.0.as_os_str()], Some(COMPLETE))?;
    crate::profile_tick("seal: complete step", t);
    t = std::time::Instant::now();
    // A read made by an open's background work (entry prefetch) can land after its step took what it copied (seen
    // under load): the strict check names it, and completing the sealed card again copies it.
    let checking: Vec<&std::ffi::OsStr> = if report {
        vec!["strict-check".as_ref(), lib.as_os_str(), sealed.0.as_os_str(), "--report".as_ref()]
    } else { vec!["strict-check".as_ref(), lib.as_os_str(), sealed.0.as_os_str()] };
    let mut check = run_tracked(&checking, Some(CHECK));
    for _ in 0..2 {
        if check.is_ok() { break; }
        std::fs::copy(&sealed.0, &answered.0).map_err(|e| e.to_string())?;
        summary.push_str(&run_tracked(&["seal-step".as_ref(), lib.as_os_str(), "complete".as_ref(), answered.0.as_os_str(), sealed.0.as_os_str()], Some(COMPLETE))?);
        check = run_tracked(&checking, Some(CHECK));
    }
    crate::profile_tick("seal: strict-check step(s)", t);
    let checked = check?;
    let summary = summary.lines().filter_map(|l| l.strip_prefix("OKSEALSTEP ")).collect::<Vec<_>>().join("; then ");
    // The report is only taken from a check that passed, and only when it really printed the lines (an older
    // ok-extract.exe beside the library prints neither, and then `reported` stays false and the caller opens the card).
    let mut seal_report = SealReport::default();
    if report {
        for line in checked.lines() {
            if let Some(rest) = line.strip_prefix("OKSTRICTMODELS") {
                seal_report.models = rest.split_whitespace().map(str::to_owned).collect();
                seal_report.reported = true;
            } else if let Some(rest) = line.strip_prefix("OKSTRICTDIGEST ") {
                let mut it = rest.split_whitespace();
                if let (Some(d), Some(p)) = (it.next(), it.next().and_then(|p| p.parse().ok())) { seal_report.digest = Some((d.to_owned(), p)); }
            }
        }
    }
    Ok((std::fs::read(&sealed.0).map_err(|e| e.to_string())?, summary, seal_report))
}

/// One step of `seal_card` in this process: "answers" (okLt recorded) or "complete" (library data copied in).
fn seal_step(lib: &Path, step: &str, card: &[u8]) -> Result<(Vec<u8>, String), String> {
    if step == "answers" { return Ok((with_tree_answers(lib, card)?, String::new())); }
    if step != "complete" { return Err(format!("seal step {step}?")); }
    let answered = card.to_vec();
    let strict = crate::okstrict::begin_sealing();
    let completing = open_outfits(lib, &answered, "sealing");
    crate::okstrict::end_sealing();
    let adds = strict.take_additions();
    let gaps = strict.gaps();
    let absent = match &completing { Err(_) => sealing_absent_gaps(lib, &answered, &gaps), Ok(()) => Vec::new() };
    if completing.is_err() {
        // What only a third-party archive this checkout has not got could serve becomes a part the card goes without,
        // recorded in it (okAb) exactly as a conversion on such a machine records it: the open reads nothing there and
        // the character shows without it. A gene of a bred child can need a mod neither parent's open ever read (her
        // mother's mod cheek under her father's original head, 2026-11-23), and a library out of version control holds
        // no model of it. Any other gap still fails the sealing.
        let left: Vec<String> = gaps.iter().filter(|g| !absent.contains(*g)).cloned().collect();
        if !left.is_empty() || absent.is_empty() { completing?; }
        eprintln!("ok-extract: sealing without {} part(s) whose archives this checkout lacks: {}", absent.len(),
            absent.iter().take(8).map(String::as_str).collect::<Vec<_>>().join("; "));
    }
    let summary = format!("added files={} zips={} zip entries={} model records={} ({} bytes){}", adds.index.files.len(), adds.index.zips.len(),
        adds.index.zips.values().map(|z| z.entries.len()).sum::<usize>(), adds.records.len(), adds.records.values().map(Vec::len).sum::<usize>(),
        if absent.is_empty() { String::new() } else { format!(", without {} part(s) only absent archives could serve", absent.len()) });
    let sealed = if adds.index.files.is_empty() && adds.index.zips.is_empty() && adds.records.is_empty() { answered } else { extend_card_pack(&answered, adds)? };
    let sealed = if absent.is_empty() { sealed } else { with_absent_parts(&sealed, &absent)? };
    Ok((sealed, summary))
}

/// The gaps of a sealing open that only a third-party archive this checkout has not got could fill (`gap_zipmods`
/// names the archives of a gap; none of them is here). The card's own absent parts (`okAb`) count as well: a strict
/// open accepts those already.
fn sealing_absent_gaps(lib: &Path, card: &[u8], gaps: &[String]) -> Vec<String> {
    if std::env::var_os("OK_STRICT_CONVERT").is_some() { return Vec::new(); }
    // `gap_zipmods` reads the library's source index (which archive holds a model).
    let keep = crate::gamefs::state_active() || crate::gamefs::activate(crate::gamefs::Mode::Replay, lib, lib).is_err();
    let known = absent_parts(card);
    let mut out: Vec<String> = gaps.iter().filter(|g| known.contains(*g) || {
        let keys = gap_zipmods(std::slice::from_ref(*g));
        !keys.is_empty() && keys.iter().all(|k| crate::gamefs::resolve_mod_archive(lib, k).is_none())
    }).cloned().collect();
    if !keep { crate::gamefs::deactivate(); }
    out.sort();
    out.dedup();
    out
}

/// The card with `parts` added to the parts it opens without (`okAb`, `absent_parts`).
pub fn with_absent_parts(card: &[u8], parts: &[String]) -> Result<Vec<u8>, String> {
    let mut all: Vec<String> = absent_parts(card).into_iter().chain(parts.iter().cloned()).collect();
    all.sort();
    all.dedup();
    crate::tree_answers::with_chunk(card, ABSENT_CHUNK, all.join("
").as_bytes())
}

/// Opens every saved outfit of the card (bytes) from the library, nothing read from or written to the open cache, with
/// cold bundle caches (an earlier open's parsed bundles would answer reads the card must make itself).
/// Garment states an OK card's outfits must open in besides the worn one: every garment half off (1), lowered (2) and
/// off (3), and the card reader's preloads (top four garments half off, the rest on or off). Opens in another state
/// ask other questions (which prefab nodes a garment has, the skeleton of the mesh that stays drawn): a conversion
/// opens these too, a strict check as well (the card reader's clothing warm load lacked 51 things of C000).
/// One eyes pattern (cha_eyeset row) of the library for each gag eye object it shows (1..3), the lowest row of each.
/// The mods zipmods a conversion's gaps name: the zip entry the library cannot serve, or the zipmods holding a model
/// whose query was missing ("<query> <model id> <args>").
fn gap_zipmods(gaps: &[String]) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    for what in gaps {
        if let Some(k) = what.strip_prefix("GAMEFS zip-entry ").and_then(|k| k.split('|').next()) { keys.push(k.to_owned()); continue; }
        // A stat of an archive itself (a guid the card's answers name lives in an archive this checkout has not got:
        // the open asks whether it is there): that archive, so the gap counts as one only it could fill.
        if let Some(k) = what.strip_prefix("GAMEFS stat ").filter(|k| k.ends_with(".zipmod")) { keys.push(k.to_owned()); continue; }
        if (what.starts_with("GAMEFS ") && !what.starts_with("GAMEFS absent-model ")) || what.starts_with("UNMEMOIZED ") { continue; }
        if let Some(id) = what.split_whitespace().find(|w| w.len() == 32).and_then(id_from_hex) { keys.extend(crate::gamefs::zips_with_model(&id)); }
    }
    keys.retain(|k| k.starts_with("mods/"));
    keys.sort();
    keys.dedup();
    keys
}

/// (once per library and process: walking the eyes patterns one by one cost seconds a card, eye_set falling back to
/// row 0 for every unknown pattern)
fn gag_eye_sets(lib: &Path) -> Vec<i32> {
    static SETS: Mutex<Vec<(PathBuf, Vec<i32>)>> = Mutex::new(Vec::new());
    let mut sets = SETS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, found)) = sets.iter().find(|(l, _)| l == lib) { return found.clone(); }
    let found = crate::eye_set::gag_patterns(lib);
    sets.push((lib.to_owned(), found.clone()));
    found
}

pub(crate) const CLOTHES_STATE_VARIANTS: [[u8; 9]; 5] = [[1; 9], [2; 9], [3; 9], [1, 1, 1, 1, 0, 0, 0, 0, 0], [1, 1, 1, 1, 3, 3, 3, 3, 3]];

/// Wearing an outfit card changes one outfit of a character card; the others keep the very bytes they were sealed and
/// checked with, and nothing is ever removed from the card's pack or its answers (both merges only add). So the
/// sealing, strict-check and remake passes may be narrowed to the outfit that changed: `OK_SEAL_ONLY_OUTFIT=<n>`,
/// set by `okclothes::file::wear_into` for the whole seal + remake, and cleared when that returns.
/// An out-of-range value opens every outfit, as before. `OK_SEAL_EVERY_OUTFIT=1` turns the narrowing off (A/B).
/// **This thread** carries the narrowing, not the whole process: the reader can be saving an edited card (which also
/// remakes it, and so also runs `open_outfits`) on another thread while a wear runs, and that save must still see every
/// outfit. The variable is for the sealing child processes only, where the whole process is this one job.
pub(crate) struct OnlyOutfitScope;
thread_local! { static ONLY_OUTFIT_HERE: std::cell::Cell<Option<i32>> = const { std::cell::Cell::new(None) }; }
impl OnlyOutfitScope {
    pub(crate) fn begin(outfit: usize) -> Self {
        ONLY_OUTFIT_HERE.with(|o| o.set(i32::try_from(outfit).ok()));
        Self
    }
}
impl Drop for OnlyOutfitScope { fn drop(&mut self) { ONLY_OUTFIT_HERE.with(|o| o.set(None)); } }
const ONLY_OUTFIT: &str = "OK_SEAL_ONLY_OUTFIT";
/// What `seal_card_mode` puts in the environment of each sealing child process it starts, so the narrowing reaches
/// the steps that run there. Never set on this process: another thread of the card reader may be remaking a card of
/// its own (a save), and that one must still see every outfit.
fn only_outfit_here() -> Option<i32> { ONLY_OUTFIT_HERE.with(std::cell::Cell::get) }
/// The one outfit the sealing passes may restrict themselves to, when it is one of this card's `outfits`.
fn only_outfit(outfits: i32) -> Option<i32> {
    if std::env::var_os("OK_SEAL_EVERY_OUTFIT").is_some() { return None; }
    // This thread's scope (the wear that set it), else what this sealing child process was started with.
    only_outfit_here()
        .or_else(|| std::env::var(ONLY_OUTFIT).ok()?.trim().parse::<i32>().ok())
        .filter(|o| *o >= 0 && *o < outfits)
}

fn open_outfits(lib: &Path, card: &[u8], what: &str) -> Result<(), String> {
    open_outfits_reporting(lib, card, what, false).map(|_| ())
}

/// The card written again with a pack holding only what opening it actually reads, plus the models its index names.
/// Returns (card, records before, records after).
///
/// Why it exists: a whole card exported from a bred child carries the union of her ancestors' packs, and that union
/// grows with every generation while what she needs does not -- measured, four generations of one lineage: pack
/// 41.4 -> 90.0 MB, records 776 -> 1514, while all seven outfits together read 340 -> 486 of them
/// (Docs/OK_BREEDING.md). The payload is all in the records (318 -> 912 MB uncompressed; the index holds 1-2 MB).
///
/// Two things it must not get wrong:
/// * The index is **inherited whole**. Not only because it is small: `begin_card_pack` would swap the gamefs overlay
///   for an empty recording one, and an open reads through the mounted `PackScope`'s overlay, so a re-recorded index
///   would come out empty. Hence the records are recorded by putting a recorder in `store.pack` directly.
/// * An index entry naming a model (`Entry::Model`) must keep its record, or an open that goes that way finds
///   nothing and the card stops opening. Those are kept whether or not this pass read them.
fn trim_card_pack(lib: &Path, card: &[u8]) -> Result<(Vec<u8>, usize, usize), String> {
    let _library = hold_library(lib)?;
    let store = active().ok_or("library not active")?;
    let chunk = png_chunk(card, PACK_CHUNK).ok_or("the card carries no pack (okLc): nothing to trim")?;
    let pack: CardPack = bincode::deserialize(&decode_card_pack_bytes(chunk)?).map_err(|e| format!("card pack: {e}"))?;
    if pack.version != CARD_PACK_VERSION { return Err(format!("card pack version {} (expected {CARD_PACK_VERSION})", pack.version)); }
    let before = pack.records.len();
    // Every outfit, whatever a narrowing elsewhere says: a trim that skipped an outfit would drop what it wears.
    let every = std::env::var_os("OK_SEAL_EVERY_OUTFIT");
    std::env::set_var("OK_SEAL_EVERY_OUTFIT", "1");
    // Opened as the reader opens it -- pack mounted, nothing recording -- while `note_pack_use` collects the records
    // the pack was asked for. Measured, not recorded: a recorder would also catch everything the open *computes*
    // from the shared library, which the card has no business carrying (that is what a recorder gave on the first
    // try: 1514 -> 1481, no trim at all).
    *PACK_USED.write().unwrap() = Some(Mutex::new(Default::default()));
    let opened = open_outfits(lib, card, "trim");
    let used = PACK_USED.write().unwrap().take().map(|u| u.into_inner().unwrap_or_else(|e| e.into_inner())).unwrap_or_default();
    if every.is_none() { std::env::remove_var("OK_SEAL_EVERY_OUTFIT"); }
    opened?;
    if used.is_empty() { return Err("the opens read nothing from the card's own pack: refusing to trim it to nothing".into()); }
    // `OK_TRIM_KEEP_NAMED_MODELS=1`: also keep **every** record of a model the index names, not just the ones the
    // opens read. Measured on the gen-4 card: that keeps 1495 of 1514 -- no trim at all, because 118 named model ids
    // own about a thousand records between them. So it is not the default; the default is "what the opens read", and
    // the card is then held to the bottom lines (opens with no game and no zipmod, every outfit, no `okAb`).
    let named: std::collections::HashSet<Id> = if std::env::var_os("OK_TRIM_KEEP_NAMED_MODELS").is_some() {
        pack.index.files.values().chain(pack.index.zips.values().flat_map(|z| z.entries.values()))
            .filter_map(|e| match e { crate::gamefs::Entry::Model(id, _) => Some(*id), _ => None }).collect()
    } else { Default::default() };
    let mut records: Vec<PackRecord> = pack.records.into_iter()
        .filter(|PackRecord(id, query, args, _)| named.contains(id) || used.contains(&(*id, query.clone(), args.clone())))
        .collect();
    records.sort_by(|a, b| (a.0, &a.1, &a.2).cmp(&(b.0, &b.1, &b.2)));
    let after = records.len();
    let _ = store;
    // Nothing to trim: the card is handed back untouched. Most cards are already minimal -- only a whole card
    // exported from a bred child carries the union -- and marking an untrimmed card as trimmed would be a lie that
    // costs it the `okTm` bytes and earns a misleading hint when it ever fails to open (measured on the 31 cards of
    // `UserData/okbreed/` that have a pack: 29 of them had nothing to trim).
    if after == before { return Ok((card.to_vec(), before, after)); }
    let trimmed = CardPack { version: CARD_PACK_VERSION, index: pack.index, records };
    let made = crate::tree_answers::with_chunk(card, PACK_CHUNK, &encode_card_pack(&trimmed)?)?;
    // The library this trim was taken against, in the card: what it dropped is what this library answered.
    let note = serde_json::json!({"library": library_identity(lib), "records_before": before, "records_after": after});
    Ok((crate::tree_answers::with_chunk(&made, TRIM_CHUNK, &serde_json::to_vec(&note).map_err(|e| e.to_string())?)?, before, after))
}

/// What to say when a trimmed card does not open: which library it was trimmed against, and which one is here. A
/// trimmed pack dropped the records the shared library answered at trim time, so a different library can ask for one
/// that is not there -- and the gap alone looks like an ordinary missing part, with nothing pointing at the trim.
/// None when the card was never trimmed, or when the library is the same one (then the trim is not the explanation).
pub fn trim_note(card: &[u8], lib: &Path) -> Option<String> {
    let note: serde_json::Value = serde_json::from_slice(png_chunk(card, TRIM_CHUNK)?).ok()?;
    trim_mismatch(note.get("library")?.as_str()?, &library_identity(lib),
        note.get("records_after").and_then(|v| v.as_u64()).unwrap_or(0),
        note.get("records_before").and_then(|v| v.as_u64()).unwrap_or(0))
}

/// The sentence `trim_note` prints, apart from where the two stamps come from. None when they are the same library:
/// then the trim is not the explanation and saying so would only mislead.
fn trim_mismatch(was: &str, now: &str, after: u64, before: u64) -> Option<String> {
    if was == now { return None; }
    Some(format!("this card's pack was trimmed against base library {was} (kept {after} of {before} records); this one \
        is {now}. A trimmed pack holds only what the opens read with that library -- convert or re-export the card \
        here, or open it with that library."))
}

#[cfg(test)]
mod library_game_tests {
    use super::*;
    fn card_bytes(marker: &str) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"\x89PNG\r\n\x1a\n");
        bytes.extend_from_slice(&0u32.to_be_bytes());
        bytes.extend_from_slice(b"IEND");
        bytes.extend_from_slice(&0u32.to_be_bytes());
        bytes.extend_from_slice(&100i32.to_le_bytes());
        bytes.push(marker.len() as u8);
        bytes.extend_from_slice(marker.as_bytes());
        bytes
    }
    fn library(dir: &Path, game: Option<&str>) {
        std::fs::create_dir_all(dir).unwrap();
        let mut marker = serde_json::json!({"format": "oklib", "version": LIBRARY_VERSION});
        if let Some(g) = game { marker.as_object_mut().unwrap().insert("game".to_owned(), serde_json::json!(g)); }
        std::fs::write(dir.join("oklib.json"), serde_json::to_vec_pretty(&marker).unwrap()).unwrap();
    }

    #[test]
    fn a_library_answers_its_own_game_and_refuses_the_other() {
        let root = std::env::temp_dir().join(format!("oklib_game_{}_{}", std::process::id(), line!()));
        let _ = std::fs::remove_dir_all(&root);
        let (kk, kks, unmarked) = (root.join("kk"), root.join("kks"), root.join("unmarked"));
        library(&kk, Some("kk"));
        library(&kks, Some("kks"));
        library(&unmarked, None);
        assert_eq!(library_game(&kk).as_deref(), Some("kk"));
        assert_eq!(library_game(&kks).as_deref(), Some("kks"));
        // Undeterminable is None, never a guess dressed up as an answer.
        assert_eq!(library_game(&unmarked), None);
        assert_eq!(library_game(&root.join("nothing-here")), None);

        let kk_card = card_bytes("【KoiKatuChara】");
        let kks_card = card_bytes("【KoiKatuCharaSun】");
        // The mismatch B 線 photographed: a KK card must not be answered from a Sunshine library.
        assert!(card_is_foreign_to_library(&kk_card, &kks), "a KK card is foreign to a Sunshine library");
        // The counter-check, so the gate is not simply "refuse everything": each game's own library still answers.
        assert!(!card_is_foreign_to_library(&kk_card, &kk), "a KK library must still answer its own KK card");
        assert!(!card_is_foreign_to_library(&kks_card, &kks), "a Sunshine library must still answer its own card");
        assert!(card_is_foreign_to_library(&kks_card, &kk), "a Sunshine card is foreign to a KK library");
        // Unmarked: asymmetric on purpose (see the function's comment). Sunshine keeps the library, KK does not.
        assert!(!card_is_foreign_to_library(&kks_card, &unmarked), "an unmarked library must keep answering Sunshine cards");
        assert!(card_is_foreign_to_library(&kk_card, &unmarked), "an unmarked library must not answer a KK card");

        // The stamp is an added field: it must not drop what the marker already holds.
        note_library_game(&unmarked, &root.join("no-exe-here")).unwrap();
        assert_eq!(library_game(&unmarked).as_deref(), Some("kks"), "no Koikatu.exe means the Sunshine side");
        let text = std::fs::read_to_string(unmarked.join("oklib.json")).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value.get("format").and_then(|v| v.as_str()), Some("oklib"));
        assert_eq!(value.get("version").and_then(|v| v.as_u64()), Some(LIBRARY_VERSION as u64));
        // A field that is not one of the two names is no answer either (a typo must not read as Sunshine).
        library(&unmarked, Some("koikatsu"));
        assert_eq!(library_game(&unmarked), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod trim_note_tests {
    use super::*;
    #[test]
    fn the_hint_only_appears_when_the_library_is_another_one() {
        assert_eq!(trim_mismatch("same", "same", 527, 1514), None, "the same library: the trim explains nothing");
        let note = trim_mismatch("trimmed-against", "here-now", 527, 1514).expect("a different library must be said");
        // Both stamps, and the numbers: whoever reads it has to be able to tell which library to look for.
        assert!(note.contains("trimmed-against") && note.contains("here-now") && note.contains("527") && note.contains("1514"), "{note}");
    }
}

#[cfg(test)]
mod strict_key_only_gap_tests {
    use super::*;

    /// **A card whose only unanswered question fed a cache key still opens.** The rule it serves: a query added
    /// after a card was converted has to be optional on that card, falling back to what it did before. This one
    /// was not -- `entry_sql_key_view` asks which archive overrides a bundle only to key the entry, the answer is
    /// `None` either way for a card that has no answer for it, and the gap that ask raised failed the open.
    ///
    /// Measured on the hundred crowd cards (2026-11-04 vintage): **C011** asked exactly one question and it came
    /// from that key, so it went from `the OK card has 1 unanswered question(s)` to `OKSTRICT ok`. Its reverse arm
    /// is the predicate itself: with `okstrict::keying()` forced to `false` this card fails again (performed by
    /// hand on the way in, and the scan below keeps the two call sites together).
    ///
    /// **It does not cover C032 or C071**: their questions are raised by drawing paths as well
    /// (`catalog_textures::apply_clothes_emblems`, `clothes_texture::composite_overlay_rgba`,
    /// `entries::meshes_for_entry_inner`), and a gap is a set, so silencing one asker of the same text leaves the
    /// others. Whether those should fall back is a product decision, not this cut.
    #[test]
    #[ignore = "local OK card (OK_STRICT_CARD, default Content/CharacterCards/CrowdAPNG/C011.png) and OK_BASE_LIBRARY=<base_v1>"]
    fn a_card_whose_only_gap_fed_a_cache_key_still_opens() {
        let lib = PathBuf::from(std::env::var("OK_BASE_LIBRARY")
            .expect("set OK_BASE_LIBRARY to the base library, or this oracle has nothing to open against"));
        let card = std::env::var("OK_STRICT_CARD")
            .unwrap_or_else(|_| "../../Content/CharacterCards/CrowdAPNG/C011.png".to_owned());
        let bytes = std::fs::read(&card).unwrap_or_else(|e| panic!("cannot read {card} ({e}) -- an oracle that \
            cannot read its card is silent in exactly the way a passing one is"));
        match open_outfits_reporting(&lib, &bytes, "strict", false) {
            Ok(_) => {}
            Err(e) => panic!("{card} must open strictly: a question asked only to build a cache key may not fail \
                an open, because the answer it gets is the same one it got before. {e}"),
        }
    }
}

/// `open_outfits`, and with `digest` the hash of **the open it already makes** of outfit 0 with every garment worn --
/// the same open `session_hash_outfit` would make, so the digest costs nothing extra. Returns it with the models the
/// opens read from the library, which is everything `okLb` needs; the digest is None when outfit 0 was not opened
/// (the narrowing is on another outfit, so outfit 0 did not change and the card's own digest still stands).
fn open_outfits_reporting(lib: &Path, card: &[u8], what: &str, digest: bool) -> Result<(Option<(String, usize)>, Vec<String>), String> {
    let _library = hold_library(lib)?;
    static N: AtomicU64 = AtomicU64::new(0);
    let dir = lib.join("work");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let temp = TempCard(dir.join(format!("{what}_{}_{}.png", std::process::id(), N.fetch_add(1, Ordering::Relaxed))));
    std::fs::write(&temp.0, card).map_err(|e| format!("{}: {e}", temp.0.display()))?;
    let nocache = std::env::var_os("OK_NOCACHE");
    std::env::set_var("OK_NOCACHE", "1");
    crate::unity::release_bundle_caches();
    let mut errors = Vec::new();
    let outfits = crate::tree_answers::outfit_count(card) as i32;
    let only = only_outfit(outfits);
    if let Some(o) = only { eprintln!("ok-extract: {what}: only outfit {o} of {outfits} (the others are unchanged)"); }
    let store = active();
    if digest { if let Some(s) = &store { s.forget_models(); } }
    // Only while a wear has narrowed this pass to one outfit. A plain `--oklib strict-check` is a correctness gate
    // other work leans on, so it keeps assembling every variant's session; this is not the place to make it cheaper.
    let variant_early_out = only.is_some() && std::env::var_os("OK_FULL_STATE_VARIANTS").is_none();
    let mut hashed = None;
    // How far this pass is, for whoever started this process to show (seal_card_mode's `run_tracked`). One line per
    // open; the opens of one outfit cost about the same, so the share is just how many are done.
    let (first, last) = (only.unwrap_or(0), only.map_or(outfits, |o| o + 1));
    let total = ((last - first).max(1) * (1 + CLOTHES_STATE_VARIANTS.len() as i32)) as f32;
    let mut opened = 0.0f32;
    let tick = |opened: f32| println!("OKPROGRESS {:.4}", opened / total);
    for outfit in first..last {
        let t = std::time::Instant::now();
        // Outfit 0 fully worn is the card's digest open; the others are opened only for what they read.
        let worn = if digest && outfit == 0 {
            session_hash_outfit(lib, &temp.0, 0).map(|(d, parts, _)| hashed = Some((d, parts))).map(|_| ())
        } else {
            crate::session::open(lib, Some(&temp.0), outfit).map(|_| ())
        };
        if let Err(e) = worn { errors.push(format!("outfit {outfit}: {e}")); }
        // The open itself no longer fails on an unanswered question -- it draws her without those parts
        // (okstrict::report_open_gaps) -- but **this gate still has to**: `ok_cards.lua verify` is this command, and a
        // gap is a conversion bug. Taken after every open, because each open replaces what it reports.
        let gaps = crate::okstrict::take_open_gaps();
        if !gaps.is_empty() { errors.push(format!("outfit {outfit}: {}", crate::okstrict::failure(&temp.0, &gaps))); }
        opened += 1.0;
        tick(opened);
        for states in CLOTHES_STATE_VARIANTS {
            let _states = crate::unity::request_clothes_states(states);
            // As a conversion opens its variants (make_ok_card): these opens exist only for what they read, so they
            // stop at `STATE_VARIANT_READ` -- after every read, before the session is assembled -- and the assembly
            // is not paid five times per outfit. Anything unanswered still fails before that point.
            let _variant = if variant_early_out { Some(crate::StateVariantScope::begin()) } else { None };
            let variant = crate::session::open(lib, Some(&temp.0), outfit).map(|_| ())
                .or_else(|e| if e == crate::STATE_VARIANT_READ { Ok(()) } else { Err(e) });
            if let Err(e) = variant { errors.push(format!("outfit {outfit} clothes {states:?}: {e}")); }
            let gaps = crate::okstrict::take_open_gaps();
            if !gaps.is_empty() { errors.push(format!("outfit {outfit} clothes {states:?}: {}", crate::okstrict::failure(&temp.0, &gaps))); }
            drop(_variant);
            opened += 1.0;
            tick(opened);
        }
        crate::profile_tick(&format!("{what}: outfit {outfit} (6 opens)"), t);
    }
    if nocache.is_none() { std::env::remove_var("OK_NOCACHE"); }
    if !errors.is_empty() { return Err(format!("{what} open failed: {}", errors.join(" | "))); }
    let touched = store.map(|s| s.touched().iter().map(id_hex).collect()).unwrap_or_default();
    Ok((hashed, touched))
}

/// The card with what a sealing open copied from the library added to its pack (a pack made when it has none).
fn extend_card_pack(card: &[u8], adds: crate::okstrict::Additions) -> Result<Vec<u8>, String> {
    let mut pack = match png_chunk(card, PACK_CHUNK) {
        Some(chunk) => {
            let raw = decode_card_pack_bytes(chunk)?;
            bincode::deserialize::<CardPack>(&raw).map_err(|e| format!("card pack: {e}"))?
        }
        None => CardPack { version: CARD_PACK_VERSION, index: Default::default(), records: Vec::new() },
    };
    if pack.version != CARD_PACK_VERSION { return Err(format!("card pack version {} (expected {CARD_PACK_VERSION})", pack.version)); }
    merge_additions(&mut pack, adds);
    crate::tree_answers::with_chunk(card, PACK_CHUNK, &encode_card_pack(&pack)?)
}

/// The OK card with `okLt`: the answers its opens take from the library's mods tree (tree_answers.rs), recorded by
/// opening it from the library and its own pack, every saved outfit, with nothing read from or written to the open
/// cache. An outfit that fails to open is left out (its questions are asked of the tree, as before).
pub fn with_tree_answers(lib: &Path, card: &[u8]) -> Result<Vec<u8>, String> {
    let _library = hold_library(lib)?;
    static N: AtomicU64 = AtomicU64::new(0);
    let dir = lib.join("work");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let temp = TempCard(dir.join(format!("answers_{}_{}.png", std::process::id(), N.fetch_add(1, Ordering::Relaxed))));
    // Which mod answers an id without a GUID stays: the library's tree need not know what the conversion's did.
    let plain = crate::cardbake::strip_answers(card).to_vec();
    let plain = match crate::tree_answers::only(card, crate::mods::COMPAT_ANSWER) { Some(kept) => crate::tree_answers::with_answers(&plain, &kept)?, None => plain };
    std::fs::write(&temp.0, &plain).map_err(|e| format!("{}: {e}", temp.0.display()))?;
    let coordinates = crate::card::parse_card_bytes_mode(card, 0, false).map(|c| c.coordinate_count).unwrap_or(1).max(1);
    let nocache = std::env::var_os("OK_NOCACHE");
    std::env::set_var("OK_NOCACHE", "1");
    crate::tree_answers::begin(lib);
    for outfit in 0..coordinates as i32 {
        if let Err(e) = crate::session::open(lib, Some(&temp.0), outfit) {
            eprintln!("ok-extract: tree answers: outfit {outfit} did not open: {e}");
        }
    }
    let payload = crate::tree_answers::end();
    if nocache.is_none() { std::env::remove_var("OK_NOCACHE"); }
    crate::tree_answers::with_answers(card, &payload?)
}

/// Root to open a card with: callers pass an empty root for self-contained
/// cards; an OK library card resolves to the configured base library
/// (`OK_BASE_LIBRARY`, a directory with `oklib.json`).
pub fn root_for_card(game: &Path, card: Option<&Path>) -> PathBuf {
    // An OK card opens from OK data only, whether or not a game directory is given.
    match (card, configured_library()) {
        (Some(card), Some(lib)) if is_library_card(card) => lib,
        _ => game.to_owned(),
    }
}

/// OK card: the original card (PNG and its card data) with a small `okLb`
/// chunk naming the library models it uses. A heavy embedded `okPv` pack is
/// dropped: the library holds every shared resource.
pub fn library_card(original: &[u8], payload: &[u8]) -> Result<Vec<u8>, String> {
    let (iend, snapshot) = crate::portable::png_snapshot(original)?;
    let mut out = Vec::with_capacity(original.len() + payload.len() + 12);
    let mut head = original[..iend].to_vec();
    if let Some(span) = snapshot { head.drain(span.start - 8..span.end + 4); }
    // An earlier okLb is replaced.
    let mut pos = 8usize;
    while pos + 12 <= head.len() {
        let len = u32::from_be_bytes(head[pos..pos + 4].try_into().unwrap()) as usize;
        if &head[pos + 4..pos + 8] == CARD_CHUNK || &head[pos + 4..pos + 8] == PACK_CHUNK || &head[pos + 4..pos + 8] == SETTINGS_CHUNK { head.drain(pos..pos + 12 + len); continue; }
        pos += 12 + len;
    }
    out.extend_from_slice(&head);
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    let mut chunk = CARD_CHUNK.to_vec();
    chunk.extend_from_slice(payload);
    out.extend_from_slice(&chunk);
    out.extend_from_slice(&crc32fast::hash(&chunk).to_be_bytes());
    out.extend_from_slice(&original[iend..]);
    Ok(out)
}

pub fn activate(dir: &Path, mode: Mode) -> Result<Arc<Store>, String> {
    let _ = unity_asset_binary::oklib_hook::HOOK.set(vendor_hook);
    // The compatibility gate (`resources.rs`): every caller that opens a card goes through here, so this is where a
    // resource pack this build cannot read is refused instead of opening a card with parts silently dropped. A
    // conversion (`Mode::Record`) is not gated -- building or rebuilding the library is the fix itself.
    if mode == Mode::Replay { crate::resources::gate(dir, None)?; }
    let store = Arc::new(Store::open(dir, mode)?);
    *STORE.write().unwrap() = Some(store.clone());
    ACTIVE.store(true, Ordering::Relaxed);
    Ok(store)
}
pub fn deactivate() {
    if let Some(store) = STORE.write().unwrap().take() { store.flush(); }
    ACTIVE.store(false, Ordering::Relaxed);
}

/// A record exists for this query (library lookups with fallback keys).
pub fn has_record<A: serde::Serialize + ?Sized>(id: Option<&Id>, method: &str, args: &A) -> bool {
    let (Some(store), Some(id)) = (active(), id) else { return false };
    let arg_bytes = bincode::serialize(args).unwrap_or_default();
    store.get_raw(id, method, &arg_bytes).is_some()
}
/// `memo` whose stored form differs from the returned value: `pack` makes
/// the stored form (e.g. textures as references), `unpack` restores it when
/// read back. Conversion returns the computed value as is.
pub fn memo_packed<A, R, F>(id: Option<&Id>, method: &str, args: &A, f: F, pack: impl FnOnce(&R) -> R, unpack: impl FnOnce(&mut R)) -> R
where A: serde::Serialize + ?Sized, R: serde::Serialize + serde::de::DeserializeOwned, F: FnOnce() -> R {
    let (Some(store), Some(id)) = (active(), id) else { return f(); };
    let arg_bytes = bincode::serialize(args).unwrap_or_default();
    // An OK card's items are answered here, not by Unity: these three children of the item's decode segment are where
    // its time goes (`Docs/CARD_OPEN_PERF_20261117.md` 第四节). Children, so they are left out of the segment total.
    let stored = if store.mode == Mode::Record && refreshing(method) { None } else {
        let _seg = crate::unity::segment("memo/read");
        store.get_raw_src(id, method, &arg_bytes)
    };
    if let Some((raw, from_pack)) = stored {
        let read = { let _seg = crate::unity::segment("memo/deserialize");
            crate::unity::with_texture_plans(|| bincode::deserialize::<R>(&raw)) };
        if let Ok(mut value) = read {
            if store.mode == Mode::Replay { store.hits.fetch_add(1, Ordering::Relaxed); }
            // Note for whoever debugs a replayed answer next: `OKLIB_REFRESH` is honoured only while
            // RECORDING (see how `stored` is computed above), so setting it on an OPEN silently does nothing.
            // An open that replays an old EMPTY answer is reported where it matters instead -- see
            // `meshes_for_maindata_with_clothes_kind`, which asks the live bundle when the record is empty
            // (2026-12-17). A line here for every memo hit was far too noisy to keep.
            let _ = from_pack;
            if !CONVERTING.load(Ordering::Relaxed) {
                let _seg = crate::unity::segment("memo/unpack");
                unpack(&mut value);
            }
            return value;
        }
    }
    if store.mode == Mode::Replay {
        if let Some(card_pack) = store.recording_pack() {
            let value = f();
            // Stored packed like the library; restoring it once now records the queries the packed form
            // refers to (textures), so the pack can restore it without the card's zipmods.
            let mut stored = pack(&value);
            if let Ok(raw) = crate::unity::with_texture_plans(|| bincode::serialize(&stored)) { card_pack.put_raw(id, method, &arg_bytes, &raw); }
            unpack(&mut stored);
            return value;
        }
        if crate::okstrict::completing_model(id) {
            let value = f();
            let mut stored = pack(&value);
            if let Ok(raw) = crate::unity::with_texture_plans(|| bincode::serialize(&stored)) { crate::okstrict::keep_record(id, method, &arg_bytes, raw); }
            unpack(&mut stored);
            return value;
        }
        store.note_missing(format!("{method} {} {}", hex(id), describe_args(&arg_bytes)));
        return f();
    }
    let value = timed(method, f);
    let stored = timed("#pack", || pack(&value));
    if let Ok(raw) = crate::unity::with_texture_plans(|| bincode::serialize(&stored)) { timed("#store", || store.put_raw(id, method, &arg_bytes, &raw)); }
    value
}

/// Run `f` through the library. `id` is the content id of the Unity source;
/// `args` the query arguments. Replay misses run `f` on the model handle (no
/// Unity data) and are listed in missing.txt.
/// Whether a replaying open has this answer. A card pack holds what the garment states its conversion opened asked for;
/// an open keeping every state also meets renderers none of those showed.
pub(crate) fn memo_known<A: serde::Serialize + ?Sized>(id: Option<&Id>, method: &str, args: &A) -> bool {
    let (Some(store), Some(id)) = (active(), id) else { return true };
    store.mode != Mode::Replay || store.get_raw(id, method, &bincode::serialize(args).unwrap_or_default()).is_some()
}

/// `OK_DEBUG_MEMO=<model id prefix>`: every memo question about that model and what answered it. The question a
/// card's strict open cannot answer was asked while recording too -- this says whether the library answered it, the
/// card pack did, or it was computed, and therefore why it did or did not end up in the card
/// (Docs/MOD_CATALOG_SUPPORT_20261126.md §4).
fn debug_memo(id: &Id, method: &str, args: &[u8], what: &str) {
    static WANT: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    let Some(want) = WANT.get_or_init(|| std::env::var("OK_DEBUG_MEMO").ok().filter(|v| !v.is_empty())) else { return };
    let hex = hex(id);
    if !hex.starts_with(want.as_str()) { return; }
    eprintln!("ok-extract: MEMO {hex} {method} {} -> {what}", describe_args(args));
}

pub fn memo<A, R, F>(id: Option<&Id>, method: &str, args: &A, f: F) -> R
where A: serde::Serialize + ?Sized, R: serde::Serialize + serde::de::DeserializeOwned, F: FnOnce() -> R {
    let (Some(store), Some(id)) = (active(), id) else { return f(); };
    let arg_bytes = bincode::serialize(args).unwrap_or_default();
    let stored = if store.mode == Mode::Record && refreshing(method) { None } else { store.get_raw(id, method, &arg_bytes) };
    debug_memo(id, method, &arg_bytes, if stored.is_some() { "stored" } else { "miss" });
    if let Some(raw) = stored {
        if let Ok(value) = crate::unity::with_texture_plans(|| bincode::deserialize::<R>(&raw)) {
            if store.mode == Mode::Replay { store.hits.fetch_add(1, Ordering::Relaxed); }
            return value;
        }
    }
    if store.mode == Mode::Replay {
        if let Some(card_pack) = store.recording_pack() {
            let value = f();
            if let Ok(raw) = crate::unity::with_texture_plans(|| bincode::serialize(&value)) { card_pack.put_raw(id, method, &arg_bytes, &raw); }
            return value;
        }
        if crate::okstrict::completing_model(id) {
            let value = f();
            if let Ok(raw) = crate::unity::with_texture_plans(|| bincode::serialize(&value)) { crate::okstrict::keep_record(id, method, &arg_bytes, raw); }
            return value;
        }
        store.note_missing(format!("{method} {} {}", hex(id), describe_args(&arg_bytes)));
        return f();
    }
    let value = timed(method, f);
    if let Ok(raw) = timed("#serialize+store", || crate::unity::with_texture_plans(|| bincode::serialize(&value))) { timed("#store", || store.put_raw(id, method, &arg_bytes, &raw)); }
    value
}

/// `OKLIB_REFRESH=query[,query...]`: while recording, these queries are
/// computed again and a changed result replaces the stored one (a fixed
/// query re-converted with `convert <lib> <threads> @list`).
fn refreshing(query: &str) -> bool {
    static LIST: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    LIST.get_or_init(|| std::env::var("OKLIB_REFRESH").unwrap_or_default().split(',')
        .map(|q| q.trim().to_owned()).filter(|q| !q.is_empty()).collect()).iter().any(|q| q == query)
}

fn describe_args(bytes: &[u8]) -> String {
    // Arguments are usually strings: show the printable part for the gap report.
    let text: String = bytes.iter().map(|&b| if (0x20..0x7f).contains(&b) { b as char } else { '.' }).collect();
    let text = text.trim_matches('.').to_owned();
    let text = if text.len() > 120 { text[..120].to_owned() } else { text };
    // Binary arguments (a skeleton topology: `skel:*` queries) print as dots: short ones also as hex, so a gap names
    // the exact key (`args=` keeps the word from reading as a 32-digit model id, gap_zipmods).
    if bytes.len() <= 64 && bytes.iter().any(|&b| !(0x20..0x7f).contains(&b)) { format!("{text} args={}", hex(bytes)) } else { text }
}

/// A replayed `memo_bytes` result read in place by `visit` (a large stored result is decompressed into a mapped
/// temporary file, not memory). None when not replaying, when a card pack is being recorded, or when the result is
/// not stored or `visit` fails: the caller then uses `memo_bytes`.
pub(crate) fn memo_bytes_visit<A: serde::Serialize + ?Sized, T>(bytes: &[u8], method: &str, args: &A, visit: impl FnOnce(&[u8]) -> Option<T>) -> Option<T> {
    if !ACTIVE.load(Ordering::Relaxed) { return None; }
    let store = active()?;
    if store.mode != Mode::Replay { return None; }
    let recording = store.recording_pack();
    if !may_read_while_recording(recording.is_some(), pack_scope().is_some_and(|s| s.store.is_some())) { return None; }
    let id = content_id(bytes);
    let arg_bytes = bincode::serialize(args).ok()?;
    // (an OK card's own model: its pack only; one it lacks goes through memo_bytes, okstrict.rs)
    let own = crate::okstrict::active().is_some()
        && (!crate::okstrict::library_model(&id) || !crate::okstrict::library_answer(method));
    let library = if own { None } else { store.get_own_source(&id, method, &arg_bytes) };
    let (raw, from_pack) = match library {
        Some(raw) => (raw, false),
        None => (store.pack().and_then(|p| p.get_own_source(&id, method, &arg_bytes))
            .inspect(|_| note_pack_use(&id, method, &arg_bytes))?, true),
    };
    let value = visit(&raw)?;
    // A pack read served here is one the caller never recomputes, so nothing else would put it in the pack being
    // recorded: recorded while serving, with the bytes the mounted pack holds (they are already the record's value).
    // The library's own answers are not recorded -- being everywhere is what the shared library is for.
    if from_pack { if let Some(card_pack) = recording { card_pack.put_raw(&id, method, &arg_bytes, &raw); } }
    store.hits.fetch_add(1, Ordering::Relaxed);
    Some(value)
}

/// Whether the read path may answer a query while a card pack is being recorded.
///
/// While recording, the read path is off: the caller has to read the real source (the library plus the game and its
/// zipmods) so that what it reads is what gets recorded. That is right for an original card becoming an OK card --
/// the source is on this machine, and **no `PackScope` is mounted on that path**.
///
/// The one exception is a card whose only source here is its own pack: a whole card exported from a bred child, whose
/// open mounts that pack as a `PackScope`. Then the mounted pack *is* the source, so it may answer, and
/// `memo_bytes_visit` records what it answers (the caller sees no miss and would record nothing).
///
/// So: with no pack mounted this is exactly the old behaviour, and the new behaviour can only happen on the new path.
/// That is the safety boundary of the whole change -- the sealing of original cards must not shift by one byte.
fn may_read_while_recording(recording: bool, pack_mounted: bool) -> bool { !recording || pack_mounted }

#[cfg(test)]
mod recording_reads_tests {
    use super::*;
    /// The safety boundary, in both directions. The second assertion is the one that matters: with no pack mounted --
    /// which is every original card being sealed -- recording still turns the read path off, exactly as before.
    #[test]
    fn a_mounted_pack_may_answer_while_recording_and_nothing_else_may() {
        assert!(may_read_while_recording(true, true), "a mounted pack is the only source there is");
        assert!(!may_read_while_recording(true, false), "sealing an original card must read the real source");
        // Not recording: the read path is on either way, as it always was.
        assert!(may_read_while_recording(false, false));
        assert!(may_read_while_recording(false, true));
    }

    /// End to end: a record only the mounted pack can answer is answered while recording, and lands in the pack being
    /// recorded. `OK_BASE_LIBRARY` is needed because the read path asks the library first.
    #[test]
    #[ignore = "needs OK_BASE_LIBRARY (the shared base library) to activate a store"]
    fn a_pack_only_record_is_served_and_recorded() {
        let Some(lib) = configured_library() else { return };
        if !lib.is_dir() { return }
        if activate(&lib, Mode::Replay).is_err() { return }
        let store = active().expect("store");
        let bytes = b"a model nothing else holds".to_vec();
        let (id, args) = (content_id(&bytes), bincode::serialize(&()).unwrap());
        let raw = bincode::serialize(&7u32).unwrap();
        let old = Arc::new(Store::in_memory([((id, "answered_by_the_pack".to_owned(), args.clone()),
            crate::unity::SourceBytes::from(raw.clone()))]));
        let scope = Arc::new(PackScope { overlay: crate::gamefs::replay_overlay_of(Default::default()),
            store: Some(old), identity: String::new(), mods_identity: String::new(),
            fallback_used: AtomicBool::new(false), pool: std::sync::OnceLock::new(), tree: None, tree_identity: String::new(), strict: None });
        let _guard = enter_pack_scope(Some(scope));
        let recorder = Arc::new(Store::recording_in_memory());
        *store.pack.write().unwrap() = Some(recorder.clone());
        let got: Option<u32> = memo_bytes_visit(&bytes, "answered_by_the_pack", &(), |raw| bincode::deserialize(raw).ok());
        *store.pack.write().unwrap() = None;
        assert_eq!(got, Some(7), "the mounted pack is the only source and must answer");
        assert_eq!(recorder.get_own(&id, "answered_by_the_pack", &args), Some(raw),
            "what the mounted pack answered has to reach the pack being recorded, or the trimmed card loses it");
    }
}

/// Memo for raw bundle/serialized bytes consumers (free functions).
pub fn memo_bytes<A, R, F>(bytes: &[u8], method: &str, args: &A, f: F) -> R
where A: serde::Serialize + ?Sized, R: serde::Serialize + serde::de::DeserializeOwned, F: FnOnce() -> R {
    if !ACTIVE.load(Ordering::Relaxed) { return f(); }
    let id = identify(bytes, method);
    memo(Some(&id), method, args, f)
}

/// `content_id` with a read-out of its own (`OK_PROFILE`). It is the one part of a library memo that touches **all**
/// the bundle's bytes: a recorded model answers by token (no hashing), but a mod's own bundle from the installation
/// has no token, so every memo over it CRC32s the whole file -- and when those bytes are a mapping, that walk is
/// where the page faults land. `clothes options` / `clothes renderer map` ask once per clothing part, which is why
/// they were the two stages the reader spent seconds in while using no CPU (2026-11-24). Off OK_PROFILE this costs
/// one `OnceLock` read per call (`profile::spot`), nothing else.
pub(crate) fn identify(bytes: &[u8], method: &str) -> Id {
    let _spot = crate::profile::spot("memo: content_id");
    let t = std::time::Instant::now();
    let id = content_id(bytes);
    let ms = t.elapsed().as_secs_f64() * 1e3;
    // Per call, when it is slow enough to matter: bytes against time says whether it is the walk or a lock.
    if ms >= 5.0 && std::env::var_os("OK_PROFILE").is_some() {
        let mib = bytes.len() as f64 / 1048576.0;
        let rate = mib / (ms / 1e3).max(1e-9);
        crate::profile::line(format!("ok-extract: PROFILE memo id {method} {mib:.1} MiB in {ms:.1}ms ({rate:.0} MiB/s)"));
    }
    id
}

/// Optional query on raw bundle bytes: replays stored records when present, computes on real Unity bytes
/// (including recording into an active card pack or `.okmodel` conversion), and returns `R::default()`
/// without recording a `missing.txt` gap on pre-existing shared `.okmodel` tokens that lack this query.
pub fn memo_bytes_optional<A, R, F>(bytes: &[u8], method: &str, args: &A, f: F) -> R
where A: serde::Serialize + ?Sized, R: Default + serde::Serialize + serde::de::DeserializeOwned, F: FnOnce() -> R {
    memo_bytes_recorded(bytes, method, args, f).unwrap_or_default()
}

/// `memo_bytes_optional` that says when there is no answer: `None` is a shared `.okmodel` token recorded before this
/// query (its Unity bytes are not here to compute it). A caller that must not act on a guess (the property editor's
/// model flags) tells "not recorded" from a value that is legitimately all defaults this way, never from the value.
pub fn memo_bytes_recorded<A, R, F>(bytes: &[u8], method: &str, args: &A, f: F) -> Option<R>
where A: serde::Serialize + ?Sized, R: serde::Serialize + serde::de::DeserializeOwned, F: FnOnce() -> R {
    if !ACTIVE.load(Ordering::Relaxed) { return Some(f()); }
    let Some(store) = active() else { return Some(f()); };
    let id = identify(bytes, method);
    let arg_bytes = bincode::serialize(args).unwrap_or_default();
    {
        let _lookup = crate::profile::spot("memo: store lookup");
        if let Some(raw) = store.get_raw_optional(&id, method, &arg_bytes) {
            if let Ok(value) = crate::unity::with_texture_plans(|| bincode::deserialize::<R>(&raw)) {
                if store.mode == Mode::Replay { store.hits.fetch_add(1, Ordering::Relaxed); }
                return Some(value);
            }
        }
    }
    if token_id(bytes).is_some() {
        return None;
    }
    let _compute = crate::profile::spot("memo: compute (no record)");
    // Which query over which model the library could not answer, and what computing it cost: an open that falls
    // through to the installation's own bundle pays the whole Unity parse here (the reader's `clothes options` /
    // `clothes renderer map` seconds, 2026-11-24).
    let t = std::time::Instant::now();
    let value = f();
    if std::env::var_os("OK_PROFILE").is_some() {
        let ms = t.elapsed().as_secs_f64() * 1e3;
        if ms >= 5.0 {
            crate::profile::line(format!("ok-extract: PROFILE memo miss {method} {} {} {:.1} MiB computed in {ms:.1}ms",
                hex(&id), describe_args(&arg_bytes), bytes.len() as f64 / 1048576.0));
        }
    }
    if store.mode == Mode::Record {
        if let Ok(raw) = crate::unity::with_texture_plans(|| bincode::serialize(&value)) { store.put_raw(&id, method, &arg_bytes, &raw); }
    } else if let Some(card_pack) = store.recording_pack() {
        if let Ok(raw) = crate::unity::with_texture_plans(|| bincode::serialize(&value)) { card_pack.put_raw(&id, method, &arg_bytes, &raw); }
    } else if crate::okstrict::completing_model(&id) {
        if let Ok(raw) = crate::unity::with_texture_plans(|| bincode::serialize(&value)) { crate::okstrict::keep_record(&id, method, &arg_bytes, raw); }
    }
    Some(value)
}

/// A session needed the contents of model `id`, which this checkout does not have.
pub fn note_absent_model(id: &Id, what: &str) {
    if let Some(store) = active() { store.note_missing(format!("absent-model {} {what}", hex(id))); }
}

/// A token reached a raw Unity loader that is not behind `memo`: a gap in the
/// recording surface. Reported once per call site label.
pub fn note_unmemoized(label: &str) {
    if let Some(store) = active() {
        let bt = std::backtrace::Backtrace::force_capture().to_string();
        let frames: Vec<&str> = bt.lines().filter(|l| l.contains("ok_extract::") && !l.contains("oklib::") && !l.contains("library_internals")).take(5).collect();
        store.note_missing(format!("UNMEMOIZED {label} {}", frames.join(" <- ").split_whitespace().collect::<Vec<_>>().join(" ")));
    }
}

/// `hash16` of `value`'s bincode bytes, hashed as they are written (the bytes are not built first).
fn hash16_serialized<T: serde::Serialize + ?Sized>(value: &T) -> Option<Id> {
    struct Hashing(sha2::Sha256);
    impl std::io::Write for Hashing {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { sha2::Digest::update(&mut self.0, b); Ok(b.len()) }
        fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
    }
    // (buffered: bincode writes every number on its own)
    let mut hashing = std::io::BufWriter::with_capacity(1 << 16, Hashing(sha2::Digest::new()));
    bincode::serialize_into(&mut hashing, value).ok()?;
    let digest = sha2::Digest::finalize(hashing.into_inner().ok()?.0);
    let mut id = [0u8; 16];
    id.copy_from_slice(&digest[..16]);
    Some(id)
}

pub fn hash16(bytes: &[u8]) -> Id {
    use sha2::Digest;
    let digest = sha2::Sha256::digest(bytes);
    let mut id = [0u8; 16];
    id.copy_from_slice(&digest[..16]);
    id
}

/// (private bytes, peak commit) of this process in MB; zeros where unknown.
pub(crate) fn process_memory_mb() -> (u64, u64) {
    #[cfg(windows)]
    {
        #[repr(C)]
        #[derive(Default)]
        struct Counters { cb: u32, faults: u32, peak_ws: usize, ws: usize, qpp: usize, qp: usize, qpnp: usize, qnp: usize, pagefile: usize, peak_pagefile: usize, private: usize }
        extern "system" {
            fn GetCurrentProcess() -> isize;
            fn K32GetProcessMemoryInfo(process: isize, counters: *mut Counters, size: u32) -> i32;
        }
        let mut c = Counters { cb: std::mem::size_of::<Counters>() as u32, ..Default::default() };
        if unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) } != 0 {
            return ((c.private >> 20) as u64, (c.peak_pagefile >> 20) as u64);
        }
    }
    (0, 0)
}

/// Highest private memory (MB) since the last `card_memory_begin`, sampled every 50 ms by a background thread.
static CARD_PEAK_MB: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// Starts measuring one card open: private memory now (MB); `card_memory_end` gives the open's peak.
pub fn card_memory_begin() -> u64 {
    static SAMPLER: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    SAMPLER.get_or_init(|| {
        std::thread::spawn(|| loop {
            CARD_PEAK_MB.fetch_max(process_memory_mb().0, Ordering::Relaxed);
            std::thread::sleep(std::time::Duration::from_millis(50));
        });
    });
    let now = process_memory_mb().0;
    CARD_PEAK_MB.store(now, Ordering::Relaxed);
    now
}
/// (private memory now, peak since `card_memory_begin`) in MB.
pub fn card_memory_end() -> (u64, u64) {
    let now = process_memory_mb().0;
    (now, CARD_PEAK_MB.fetch_max(now, Ordering::Relaxed).max(now))
}
/// One line per card open: where it started, its peak and what it added at its peak, and what it left.
pub fn card_memory_line(phase: &str, card: &Path, start: u64) -> String {
    let (now, peak) = card_memory_end();
    format!("OKCHECK memory\t{phase}\t{}\tstart={start}MB\tcard_peak={peak}MB\tadded={}MB\tafter={now}MB", card.display(), peak.saturating_sub(start))
}

fn session_digest(game: &Path, card: &Path) -> Result<(String, usize, Vec<u8>), String> {
    session_digest_outfit(game, card, 0)
}
/// `session_digest_outfit` without the bytes: the serialized session goes straight into the hash (a conversion only
/// needs the digest; the session's bytes were a buffer of hundreds of MB grown by doubling, then hashed).
fn session_hash_outfit(game: &Path, card: &Path, outfit: i32) -> Result<(String, usize, Vec<u8>), String> {
    struct Hashing(sha2::Sha256);
    impl std::io::Write for Hashing {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { sha2::Digest::update(&mut self.0, b); Ok(b.len()) }
        fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
    }
    let session = crate::session::open(game, Some(card), outfit)?;
    // (buffered: bincode writes every number on its own)
    let mut hashing = std::io::BufWriter::with_capacity(1 << 16, Hashing(sha2::Digest::new()));
    session.write_preview(&mut hashing)?;
    let digest = sha2::Digest::finalize(hashing.into_inner().map_err(|e| e.to_string())?.0);
    let mut id = [0u8; 16];
    id.copy_from_slice(&digest[..16]);
    Ok((hex(&id), session.parts.len(), Vec::new()))
}
fn session_digest_outfit(game: &Path, card: &Path, outfit: i32) -> Result<(String, usize, Vec<u8>), String> {
    let session = crate::session::open(game, Some(card), outfit)?;
    let bytes = session.to_preview_bytes()?;
    Ok((hex(&hash16(&bytes)), session.parts.len(), bytes))
}

fn summarize(v: &serde_json::Value) -> String {
    let s = v.to_string();
    if s.len() > 100 { format!("{}...({} chars)", &s[..100], s.len()) } else { s }
}
pub(crate) fn diff_json_pub(a: &serde_json::Value, b: &serde_json::Value, path: String, out: &mut Vec<String>) { diff_json(a, b, path, out) }
fn diff_json(a: &serde_json::Value, b: &serde_json::Value, path: String, out: &mut Vec<String>) {
    use serde_json::Value;
    if a == b || out.len() >= 400 { return; }
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for (k, va) in x {
                match y.get(k) { Some(vb) => diff_json(va, vb, format!("{path}.{k}"), out), None => out.push(format!("{path}.{k}: only in A")) }
            }
            for k in y.keys() { if !x.contains_key(k) { out.push(format!("{path}.{k}: only in B")); } }
        }
        (Value::Array(x), Value::Array(y)) => {
            let scalar = x.iter().chain(y.iter()).all(|v| v.is_number() || v.is_null());
            if scalar || x.len() != y.len() {
                let first = x.iter().zip(y.iter()).position(|(p, q)| p != q);
                out.push(format!("{path}: len {} vs {} first difference at {:?}", x.len(), y.len(), first));
                if !scalar { for (i, (p, q)) in x.iter().zip(y.iter()).enumerate().take(4) { diff_json(p, q, format!("{path}[{i}]"), out); } }
            } else {
                for (i, (p, q)) in x.iter().zip(y.iter()).enumerate() { diff_json(p, q, format!("{path}[{i}]"), out); }
            }
        }
        _ => out.push(format!("{path}: {} vs {}", summarize(a), summarize(b))),
    }
}

fn parity_file(lib: &Path) -> PathBuf { lib.join("parity.tsv") }
fn read_parity(lib: &Path) -> HashMap<String, String> {
    std::fs::read_to_string(parity_file(lib)).unwrap_or_default().lines()
        .filter_map(|l| l.split_once('\t')).map(|(a, b)| (a.to_owned(), b.to_owned())).collect()
}
fn card_key(card: &Path) -> String { card.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }

/// `ok-extract <game> --oklib <command> ...`
///   record <lib> <card>...  open cards on the installation, record queries
///   replay <lib> <card>...  open cards on <lib>/root only, compare with record
///   live <card>...          digest of a normal open (no library)
/// The tree's two maps, carried by the library as a database so that no open ever reads the tree (modsindex.rs):
/// which archive declares each GUID, which archive replaces each abdata bundle. One walk of the installation, here,
/// replaces the whole-tree scans the opens used to do -- and the two per-installation cache files they kept, which
/// are removed if they are still lying about. Must run with no library active (see the call in `shared-ignore`).
fn write_mods_index(game: &Path, lib: &Path) -> Result<(), String> {
    debug_assert!(active().is_none(), "the index must be built from the installation, not from the library");
    let mods_dir = if game.file_name().is_some_and(|n| n.eq_ignore_ascii_case("mods")) { game.to_path_buf() } else { game.join("mods") };
    if !mods_dir.is_dir() {
        println!("OKLIB MODS INDEX skipped: {} is not a directory (an original card's open needs it: rerun with the game)", mods_dir.display());
        return Ok(());
    }
    // One body with the in-process rebuild the reader asks for (`modsindex::reindex`): the walk, the atomic write,
    // the two stale per-installation caches, and dropping what this process remembers. The CLI exits straight after,
    // so the dropping costs it nothing -- and a second body would be a second place for the walk order to drift.
    let r = crate::modsindex::reindex(lib, &mods_dir)?;
    println!("OKLIB MODS INDEX {} guids={} overrides={} archives={} from {}",
        crate::modsindex::DB_FILE, r.guid_rows, r.override_rows, r.archives, mods_dir.display());
    Ok(())
}

pub fn cli(game: &Path, args: &[String]) -> Result<(), String> {
    let command = args.first().map(String::as_str).unwrap_or("");
    let lib = args.get(1).map(PathBuf::from);
    // **The offline work that is allowed to read the whole installation**, said by name rather than guessed. These
    // commands exist to walk it: the index is built from every archive's manifest, the shared lists from every
    // model's sources, and a conversion reads what a card uses whether or not the card names it. Everything else --
    // every open -- is held to the card's own archives by `gamefs::may_really_open` (2026-12-17).
    let _offline = matches!(command, "convert" | "card" | "cards" | "mods-index" | "shared-ignore" | "split-local"
        | "record" | "replay" | "seal" | "remake" | "repack")
        .then(crate::gamefs::OfflineWork::begin);
    match command {
        "record" | "replay" => {
            let lib = lib.ok_or("library directory required")?;
            let mode = if command == "record" { Mode::Record } else { Mode::Replay };
            // Replay: the library directory is the game root; nothing else is read.
            let root = if mode == Mode::Record { game.to_owned() } else { lib.clone() };
            let store = activate(&lib, mode)?;
            crate::gamefs::activate(if mode == Mode::Record { crate::gamefs::Mode::Record } else { crate::gamefs::Mode::Replay }, &root, &lib)?;
            let expected = read_parity(&lib);
            // OK_RECORD_STATUS (studio_status::StatusOverride JSON, e.g. {"eyes_ptn":23}): open the cards as an OK Studio
            // scene overrides them, so what that look needs (a gag eye set's parts) is recorded into the library too.
            // Such an open is not the card's own look: its digest is not written to the parity file.
            let status: Option<crate::studio_status::StatusOverride> = match std::env::var("OK_RECORD_STATUS") {
                Ok(s) if !s.trim().is_empty() => Some(serde_json::from_str(&s).map_err(|e| format!("OK_RECORD_STATUS: {e}"))?),
                _ => None,
            };
            let mut failures = 0;
            for card in &args[2..] {
                let card = Path::new(card);
                let started = std::time::Instant::now();
                let (hits0, miss0, stored0) = (store.hits.load(Ordering::Relaxed), store.misses.load(Ordering::Relaxed), store.stored.load(Ordering::Relaxed));
                let _scope = status.clone().map(crate::studio_status::request);
                match session_digest(&root, card) {
                    Ok((digest, parts, _)) if status.is_some() => {
                        println!("OKLIB RECORDED-STATUS {} parts={parts} digest={digest} {:.1}s misses={} stored={}", card_key(card), started.elapsed().as_secs_f64(),
                            store.misses.load(Ordering::Relaxed) - miss0, store.stored.load(Ordering::Relaxed) - stored0);
                    }
                    Ok((digest, parts, bytes)) => {
                        let verdict = match (mode, expected.get(&card_key(card))) {
                            (Mode::Replay, Some(want)) if *want == digest => "MATCH",
                            (Mode::Replay, Some(_)) => { failures += 1; "DIFFERENT" }
                            (Mode::Replay, None) => "UNRECORDED",
                            (Mode::Record, _) => {
                                let mut all = read_parity(&lib);
                                all.insert(card_key(card), digest.clone());
                                let mut lines: Vec<_> = all.iter().map(|(k, v)| format!("{k}\t{v}")).collect();
                                lines.sort();
                                let _ = std::fs::write(parity_file(&lib), lines.join("\n") + "\n");
                                "RECORDED"
                            }
                        };
                        if verdict == "DIFFERENT" || std::env::var_os("OKLIB_KEEP").is_some() {
                            let _ = std::fs::write(lib.join(format!("{}.{command}.{digest}.okpreview", card_key(card))), &bytes);
                            let _ = std::fs::write(lib.join(format!("{}.{command}.okpreview", card_key(card))), &bytes);
                        }
                        println!("OKLIB {verdict} {} parts={parts} digest={digest} {:.1}s hits={} misses={} stored={}", card_key(card),
                            started.elapsed().as_secs_f64(), store.hits.load(Ordering::Relaxed) - hits0,
                            store.misses.load(Ordering::Relaxed) - miss0, store.stored.load(Ordering::Relaxed) - stored0);
                    }
                    Err(e) => { failures += 1; println!("OKLIB ERROR {} {e}", card_key(card)); }
                }
                store.flush();
                crate::gamefs::save(&lib)?;
            }
            let (files, dirs, zips) = crate::gamefs::stats();
            println!("OKLIB sources files={files} dirs={dirs} zips={zips}");
            crate::gamefs::deactivate();
            println!("OKLIB records={} conflicts={} missing_kinds={}", store.len(), store.conflicts.load(Ordering::Relaxed), store.missing_list().len());
            deactivate();
            if failures > 0 { return Err(format!("{failures} card(s) failed")); }
        }
        "probe" => {
            // probe <lib> record|replay: catalogs as the pipeline sees them.
            let lib = lib.ok_or("library directory required")?;
            let replay = args.get(2).map(String::as_str) == Some("replay");
            let root = if replay { lib.clone() } else { game.to_owned() };
            activate(&lib, if replay { Mode::Replay } else { Mode::Record })?;
            crate::gamefs::activate(if replay { crate::gamefs::Mode::Replay } else { crate::gamefs::Mode::Record }, &root, &lib)?;
            let vanilla = crate::list::load_characustom_dir(&root.join("abdata/list/characustom"));
            let mods = crate::list::load_mods_catalog(&root.join("mods"));
            let guids = crate::mods::find_guids(&root.join("mods"), None);
            let mut cats: BTreeMap<i32, usize> = BTreeMap::new();
            for (c, _) in vanilla.by_id.keys() { *cats.entry(*c).or_default() += 1; }
            println!("OKLIB PROBE vanilla={} mods={} guids={} categories={:?}", vanilla.by_id.len(), mods.by_id.len(), guids.len(), cats);
            if let (Some(c), Some(i)) = (args.get(3).and_then(|v| v.parse::<i32>().ok()), args.get(4).and_then(|v| v.parse::<i32>().ok())) {
                let e = mods.get(c, i);
                println!("OKLIB PROBE entry {c}/{i}: {:?} zip={:?}", e.map(|e| &e.name), e.and_then(|e| e.extra.get("__zip")));
            }
            deactivate();
            crate::gamefs::deactivate();
        }
        "convert" => {
            // convert <lib> [threads] [filter]
            let lib = lib.ok_or("library directory required")?;
            let threads = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(8);
            crate::oklib_convert::convert(game, &lib, threads, args.get(3).map(String::as_str))?;
        }
        "card" => {
            // card <lib> <card> <out>: OK card = original card + okLb (models used).
            let lib = lib.ok_or("library directory required")?;
            let card = PathBuf::from(args.get(2).ok_or("card required")?);
            let out = PathBuf::from(args.get(3).ok_or("output required")?);
            crate::clothes_gpu::keep_results();
            let original = std::fs::read(&card).map_err(|e| e.to_string())?;
            ensure_library(&lib)?;
            let store = active().ok_or("library not active")?;
            store.forget_models();
            let (hits0, miss0) = (store.hits.load(Ordering::Relaxed), store.misses.load(Ordering::Relaxed));
            let started = std::time::Instant::now();
            let (digest, parts, bytes, pack_len) = remake_ok_card(&lib, game, &card)?;
            let models: Vec<String> = store.touched().iter().map(id_hex).collect();
            println!("OKCARD pack={pack_len} bytes");
            let ratio = bytes.len() as f64 / original.len() as f64;
            println!("OKCARD {} parts={parts} digest={digest} models={} {:.1}s hits={} misses={} original={} card={} ratio={ratio:.4}",
                card.display(), models.len(), started.elapsed().as_secs_f64(), store.hits.load(Ordering::Relaxed) - hits0,
                store.misses.load(Ordering::Relaxed) - miss0, original.len(), bytes.len());
            store.flush();
            let absent = LAST_ABSENT_ZIPMODS.lock().unwrap().clone();
            let size_rule = check_ok_card_size_with_sources(original.len() as u64, bytes.len() as u64, pack_len,
                card_zipmod_bytes(game, &card) + LAST_UNNAMED_ZIPMOD_BYTES.load(Ordering::Relaxed), absent.len());
            println!("OKCARD size {}", size_rule.message());
            if !absent.is_empty() { println!("OKCARD absent zipmods {}", absent.join(" | ")); }
            for row in crate::outfit_gaps::empty_slots() { println!("OKCARD missing {row}"); }
            // The write waits for the size rule: before 2026-12-12 it ran first, so a refused
            // conversion left a file at `out` that opens as an original card (the reading is in
            // `conversion_output_path`).
            let opens = check_made_card(&lib, &out, &bytes);
            let written = conversion_output_path(&out, !size_rule.is_too_big() && opens.is_ok());
            std::fs::write(&written, &bytes).map_err(|e| e.to_string())?;
            if let Err(why) = opens {
                println!("OKCARD refused: the bytes went to {} -- that file is NOT a card, and nothing was written to {}", written.display(), out.display());
                return Err(why);
            }
            if size_rule.is_too_big() {
                println!("OKCARD refused: the bytes went to {} -- that file is NOT a card, and nothing was \
                    written to {}", written.display(), out.display());
            }
            if size_rule.is_too_big() { return Err(size_rule.message().to_owned()); }
        }
        "card-outfit" => {
            // card-outfit <lib> <card> <out> <outfit> [threads]: one explicitly selected saved outfit (Studio's saved
            // coordinate), exactly as ok_okcard_make_outfit does in-process: the same call, the same bytes written,
            // the same summary line. The KStudio scene importer runs one of these per character so the characters
            // convert at the same time: within a process only one original card can be open at a time
            // (ORIGINAL_OPEN, the fallback directories are process-wide), so parallel cards need parallel processes.
            let lib = lib.ok_or("library directory required")?;
            let card = PathBuf::from(args.get(2).ok_or("card required")?);
            let out = PathBuf::from(args.get(3).ok_or("output required")?);
            let outfit: i32 = args.get(4).ok_or("outfit required")?.parse().map_err(|_| "outfit must be a number".to_owned())?;
            // Optional thread share (as `cards` gives its workers): several of these run at once on one machine.
            // Set before any pool is built, so cpu_threads() answers with it.
            if let Some(threads) = args.get(5).filter(|t| t.parse::<usize>().is_ok_and(|n| n > 0)) { std::env::set_var("OK_THREADS", threads); }
            // As the FFI resolves it: the given installation, else OK_GAME_ROOT, else none.
            let game = if game.as_os_str().is_empty() || !game.is_dir() {
                std::env::var_os("OK_GAME_ROOT").map(PathBuf::from).filter(|g| g.is_dir()).unwrap_or_default()
            } else { game.to_owned() };
            let (digest, parts, bytes, pack) = remake_ok_card_for_outfit(&lib, &game, &card, outfit)?;
            std::fs::write(&out, &bytes).map_err(|e| format!("{}: {e}", out.display()))?;
            println!("OKCARDOUTFIT {digest} parts={parts} pack={pack}");
        }
        "cards" => {
            // cards <lib> <card list> <out dir>: `card` for every listed original card (convert in one pass, okstrict.rs).
            // Worker processes (OK_CARDS_WORKERS, default half the hardware threads, at most 16) each set up the
            // library once and convert cards one after another; every card starts from released caches. A worker
            // takes its cards one at a time on stdin (card list "-").
            let lib = lib.ok_or("library directory required")?;
            let list_arg = args.get(2).ok_or("card list required")?;
            let list = if list_arg == "-" { String::new() } else { std::fs::read_to_string(list_arg).map_err(|e| e.to_string())? };
            let out_dir = PathBuf::from(args.get(3).ok_or("output directory required")?);
            std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
            ensure_library(&lib)?;
            let started = std::time::Instant::now();
            let (mut done, mut failed) = (0, 0);
            if std::env::var_os("OK_CARDS_IN_PROCESS").is_none() {
                let cards: Vec<String> = list.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect();
                let workers = std::env::var("OK_CARDS_WORKERS").ok().and_then(|v| v.parse().ok())
                    .unwrap_or_else(|| (std::thread::available_parallelism().map_or(8, |n| n.get()) / 2).clamp(1, 16)).clamp(1, cards.len().max(1))
                    .min(crate::MAX_THREADS / 2); // with two threads each, the workers together stay within MAX_THREADS
                let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                // The workers share the machine: each one's pools get its part of the hardware threads.
                let threads = (crate::cpu_threads() / workers).max(2);
                // Cards are handed out one at a time, each worker asking for the next when it is done: their costs differ
                // several times over, and shares fixed in advance left workers idle while one went through heavy cards.
                let queue = std::sync::Arc::new(Mutex::new(cards.iter().cloned().collect::<std::collections::VecDeque<String>>()));
                let runs: Vec<_> = (0..workers).map(|_| {
                    let (exe, game, lib, out_dir, queue) = (exe.clone(), game.to_owned(), lib.clone(), out_dir.clone(), queue.clone());
                    std::thread::spawn(move || -> Result<Vec<String>, String> {
                        use std::io::{BufRead, Write};
                        let mut child = std::process::Command::new(&exe).arg(&game).arg("--oklib").arg("cards").arg(&lib).arg("-").arg(&out_dir)
                            .env("OK_CARDS_IN_PROCESS", "1").env("OK_THREADS", threads.to_string()).env("RAYON_NUM_THREADS", threads.to_string())
                            .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::inherit())
                            .spawn().map_err(|e| e.to_string())?;
                        let mut input = child.stdin.take().ok_or("worker stdin")?;
                        let mut output = std::io::BufReader::new(child.stdout.take().ok_or("worker stdout")?).lines();
                        let mut results = Vec::new();
                        loop {
                            let Some(card) = queue.lock().unwrap().pop_front() else { break };
                            let answer = writeln!(input, "{card}").and_then(|_| input.flush()).ok().and_then(|_| loop {
                                match output.next() {
                                    Some(Ok(l)) if l.starts_with("OKCARDS ok") || l.starts_with("OKCARDS error") => break Some(l),
                                    Some(Ok(_)) => continue,
                                    _ => break None,
                                }
                            });
                            match answer {
                                Some(line) => { println!("{line}"); results.push(line); }
                                None => { results.push(format!("OKCARDS error\t{card}\tthe worker ended ({:?})\t0.0s", child.try_wait())); break; }
                            }
                        }
                        drop(input);
                        let _ = child.wait();
                        Ok(results)
                    })
                }).collect();
                let mut seconds = 0.0;
                let mut lines = Vec::new();
                for run in runs { lines.extend(run.join().map_err(|_| "worker thread panicked")??); }
                // Cards no worker was left to take (all of them ended).
                lines.extend(queue.lock().unwrap().drain(..).map(|card| format!("OKCARDS error\t{card}\tno worker left\t0.0s")));
                for line in &lines {
                    if line.starts_with("OKCARDS ok") { done += 1 } else { failed += 1; if line.ends_with("\t0.0s") { println!("{line}"); } }
                    seconds += line.split('\t').find_map(|f| f.strip_suffix('s').and_then(|v| v.parse::<f64>().ok())).unwrap_or(0.0);
                }
                println!("OKCARDS finished {done} made, {failed} failed in {:.1}s with {workers} workers ({seconds:.1}s converting in all, {:.2}s a card)",
                    started.elapsed().as_secs_f64(), seconds / (done + failed).max(1) as f64);
                return Ok(());
            }
            // The process's one-time scans of the library's mods tree (GUIDs, MaterialEditor manifests, catalogues), all
            // at once before the first card: they used to land on whichever card first asked (2–3 s of that card).
            crate::prewarm(&lib)?;
            crate::clothes_gpu::keep_results();
            let given: Box<dyn Iterator<Item = String>> = if list_arg == "-" { Box::new(std::io::stdin().lines().map_while(Result::ok)) }
                else { Box::new(list.lines().map(str::to_owned).collect::<Vec<_>>().into_iter()) };
            for card in given.map(|l| l.trim().to_owned()).filter(|l| !l.is_empty()).map(PathBuf::from) {
                // Nothing an earlier card's open kept in this process may stand in for this card's reads: every one of
                // them must reach the recorder.
                crate::unity::release_bundle_caches();
                crate::clear_entry_memo();
                let t0 = std::time::Instant::now();
                crate::clothes_gpu::GPU_NANOS.store(0, Ordering::Relaxed);
                crate::clothes_gpu::GPU_CALLS.store(0, Ordering::Relaxed);
                let original_len = std::fs::metadata(&card).map(|m| m.len()).unwrap_or(0);
                let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| remake_ok_card(&lib, game, &card))).unwrap_or_else(|_| Err("panic".into()));
                match made {
                    Ok((digest, parts, bytes, pack_len)) => {
                        let out = out_dir.join(card.file_name().unwrap_or_default());
                        let absent_names = LAST_ABSENT_ZIPMODS.lock().unwrap().clone();
                        // **The batch gets the same gate as one card, and prints all three of its outcomes.**
                        // It had none until 2026-12-12, so a card the single-card path refuses was produced here
                        // in silence -- and before `conversion_output_path` it looked like a finished card. A
                        // two-outcome gate could not be added: 11 of the 12 KK compat cards "exceed" a
                        // denominator that collapsed because their mods are not installed, so the batch would
                        // have started refusing almost every card for a reason about this machine (the readings
                        // are in Docs/PAIN_POINTS_IMPL_1_4_5_9_20261207.md). Unevaluated cards are still
                        // written and still counted as made; only a card with complete sources can fail here.
                        let size = check_ok_card_size_with_sources(original_len, bytes.len() as u64, pack_len,
                            card_zipmod_bytes(game, &card) + LAST_UNNAMED_ZIPMOD_BYTES.load(Ordering::Relaxed),
                            absent_names.len());
                        let opens = check_made_card(&lib, &out, &bytes);
                        let written = conversion_output_path(&out, !size.is_too_big() && opens.is_ok());
                        std::fs::write(&written, &bytes).map_err(|e| e.to_string())?;
                        if let Err(why) = opens {
                            failed += 1;
                            println!("OKCARDS error\t{}\t{} (bytes went to {}, which is NOT a card)\t{:.1}s",
                                card.display(), why.replace(['\t', '\n'], " "), written.display(), t0.elapsed().as_secs_f64());
                            let _ = std::io::Write::flush(&mut std::io::stdout());
                            continue;
                        }
                        if size.is_too_big() {
                            failed += 1;
                            println!("OKCARDS error\t{}\t{} (bytes went to {}, which is NOT a card)\t{:.1}s",
                                card.display(), size.message(), written.display(), t0.elapsed().as_secs_f64());
                            let _ = std::io::Write::flush(&mut std::io::stdout());
                            continue;
                        }
                        done += 1;
                        let absent = absent_names.join(" | ");
                        // `absent` names zipmod files this machine lacks (other tools read it as file names, okAb);
                        // `missing` names the slots that made nothing, whatever the reason -- hair and hair
                        // accessories among them, which `absent` never showed.
                        let missing = crate::outfit_gaps::empty_slots().join(" | ");
                        println!("OKCARDS ok\t{}\t{digest}\tparts={parts}\tpack={pack_len}\t{:.1}s\tabsent={absent}\tmissing={missing}\tsize={}",
                            card.display(), t0.elapsed().as_secs_f64(), size.message());
                        if std::env::var_os("OK_PROFILE").is_some() { eprintln!("OKPROFILE gpu {:.2}s in {} calls", crate::clothes_gpu::GPU_NANOS.load(Ordering::Relaxed) as f64 / 1e9, crate::clothes_gpu::GPU_CALLS.load(Ordering::Relaxed)); }
                    }
                    Err(e) => { failed += 1; println!("OKCARDS error\t{}\t{}\t{:.1}s", card.display(), e.replace(['\t', '\n'], " "), t0.elapsed().as_secs_f64()); }
                }
                let _ = std::io::Write::flush(&mut std::io::stdout());
            }
            if let Some(store) = active() { store.flush(); }
            println!("OKCARDS finished {done} made, {failed} failed in {:.0}s", started.elapsed().as_secs_f64());
        }
        "okcard-check" => {
            // okcard-check <lib> <OK card dir> <original card list> [live]: acceptance of `cards` output in one process.
            //   closed: each OK card reopened from the library and its own pack only must give the digest it recorded;
            //   live (optional): the original card in game mode must give it too. One line per card:
            //   OKCHECK <verdict>\t<original>\t<recorded>\t<closed>\t<live>\tgaps=N\tgame_reads=N (accesses to the installation)
            let lib = lib.ok_or("library directory required")?;
            let dir = PathBuf::from(args.get(2).ok_or("OK card directory required")?);
            let list = std::fs::read_to_string(args.get(3).ok_or("card list required")?).map_err(|e| e.to_string())?;
            let cards: Vec<PathBuf> = list.lines().map(str::trim).filter(|l| !l.is_empty()).map(PathBuf::from).collect();
            let want_live = args[4..].iter().any(|a| a == "live");
            // warm: store each verified OK card in the game's open-card cache.
            let warm = args[4..].iter().any(|a| a == "warm");
            let started = std::time::Instant::now();
            let mut live: Vec<String> = vec!["-".into(); cards.len()];
            if want_live {
                deactivate();
                crate::gamefs::deactivate();
                for (i, card) in cards.iter().enumerate() {
                    let start = card_memory_begin();
                    live[i] = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| live_digest(game, card))).ok().and_then(Result::ok).map(|d| d.0).unwrap_or_else(|| "error".into());
                    crate::unity::release_bundle_caches();
                    eprintln!("{}", card_memory_line("live", card, start));
                }
            }
            ensure_library(&lib)?;
            crate::gamefs::set_fallback(Vec::new());
            // The original installation (the game argument, else OK_GAME_ROOT) must not be touched by a closed open.
            let installation = Some(game.to_owned()).filter(|g| g.is_dir()).or_else(|| std::env::var_os("OK_GAME_ROOT").map(PathBuf::from));
            let (mut pass, mut fail) = (0, 0);
            for (i, card) in cards.iter().enumerate() {
                let ok_card = dir.join(card.file_name().unwrap_or_default());
                let recorded = library_card_digest(&ok_card).unwrap_or_else(|| "-".into());
                if let Some(s) = active() { s.clear_missing(); }
                crate::gamefs::reset_fallback_used();
                crate::gamefs::watch_root(installation.as_deref());
                let start = card_memory_begin();
                let opened = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| session_digest(&lib, &ok_card))).ok().and_then(Result::ok);
                let closed = opened.as_ref().map(|d| d.0.clone()).unwrap_or_else(|| "error".into());
                let game_reads = crate::gamefs::watched_accesses() + usize::from(crate::gamefs::fallback_used());
                crate::gamefs::watch_root(None);
                let gap_list = active().map(|s| s.missing_list()).unwrap_or_default();
                let gaps = gap_list.len();
                if std::env::var_os("OKCHECK_GAPS").is_some() { for (what, n) in &gap_list { println!("OKCHECK gap\t{n}\t{what}"); } }
                let ok = recorded != "-" && closed == recorded && gaps == 0 && game_reads == 0 && (!want_live || live[i] == recorded);
                if ok { pass += 1; } else { fail += 1; }
                if ok && warm { if let (Some(key), Some(d)) = (session_cache_key(&lib, &ok_card, 0), opened.as_ref()) { session_cache_warm(&key, &d.2, ""); } }
                drop(opened);
                crate::unity::release_bundle_caches();
                println!("OKCHECK {}\t{}\t{recorded}\t{closed}\t{}\tgaps={gaps}\tgame_reads={game_reads}", if ok { "MATCH" } else { "DIFFERENT" }, card.display(), live[i]);
                eprintln!("{}", card_memory_line("closed", card, start));
            }
            println!("OKCHECK finished {pass} match, {fail} different in {:.0}s", started.elapsed().as_secs_f64());
        }
        "okcard-verify" => {
            // okcard-verify <lib> <card list>: for each original card: game-mode digest, the OK card made from
            //   the library plus its zipmods (with its pack), and that OK card reopened from OK data alone
            //   (no game, no zipmods). work/okcard_verify.tsv:
            //   card, verdict, live, OK card (closed), ratio, pack bytes, seconds, detail.
            use std::io::Write;
            let lib = lib.ok_or("library directory required")?;
            let list = std::fs::read_to_string(args.get(2).ok_or("card list required")?).map_err(|e| e.to_string())?;
            let work = lib.join("work");
            let cards_dir = work.join("okcards");
            std::fs::create_dir_all(&cards_dir).map_err(|e| e.to_string())?;
            let mut out = std::fs::OpenOptions::new().create(true).append(true).open(work.join("okcard_verify.tsv")).map_err(|e| e.to_string())?;
            for card in list.lines().map(str::trim).filter(|l| !l.is_empty()).map(PathBuf::from) {
                let t0 = std::time::Instant::now();
                let live = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| live_digest(game, &card))).unwrap_or_else(|_| Err("panic".into()));
                let t_live = t0.elapsed().as_secs_f64();
                let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| remake_ok_card(&lib, game, &card))).unwrap_or_else(|_| Err("panic".into()));
                deactivate();
                crate::gamefs::deactivate();
                let (ok_path, ratio, pack_len) = match &made {
                    Ok((_, _, bytes, pack)) => {
                        let path = cards_dir.join(card.file_name().unwrap_or_default());
                        let _ = std::fs::write(&path, bytes);
                        (Some(path), bytes.len() as f64 / std::fs::metadata(&card).map(|m| m.len()).unwrap_or(1).max(1) as f64, *pack)
                    }
                    Err(_) => (None, 0.0, 0),
                };
                let t_made = t0.elapsed().as_secs_f64();
                // Closed: library plus the card's pack only.
                let closed = match &ok_path {
                    Some(p) => std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { ensure_library(&lib)?; session_digest(&lib, p) })).unwrap_or_else(|_| Err("panic".into())),
                    None => Err("no OK card".into()),
                };
                let gaps = active().map(|s| s.missing_list().len()).unwrap_or(0);
                eprintln!("OKCARDV TIME live={t_live:.1}s make={:.1}s closed={:.1}s", t_made - t_live, t0.elapsed().as_secs_f64() - t_made);
                deactivate();
                crate::gamefs::deactivate();
                let d = |r: &Result<(String, usize, Vec<u8>), String>| r.as_ref().map(|x| x.0.clone()).unwrap_or_else(|_| "-".into());
                let verdict = match (&live, &made, &closed) {
                    (Ok(a), Ok(b), Ok(c)) if a.0 == b.0 && b.0 == c.0 => "MATCH",
                    (Ok(a), Ok(b), Ok(_)) if a.0 == b.0 => "CLOSED_DIFFERENT",
                    (Ok(_), Ok(_), Ok(_)) => "DIFFERENT",
                    (Err(_), _, _) => "LIVE_ERROR",
                    (_, Err(_), _) => "MAKE_ERROR",
                    (_, _, Err(_)) => "CLOSED_ERROR",
                };
                let detail = match (&live, &made, &closed) {
                    (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => e.replace(['\t', '\n'], " "),
                    _ => format!("gaps={gaps}"),
                };
                let original_len = std::fs::metadata(&card).map(|m| m.len()).unwrap_or(0);
                let size = match &made {
                    Ok((_, _, bytes, pack)) => check_ok_card_size(original_len, bytes.len() as u64, *pack, card_zipmod_bytes(game, &card) + LAST_UNNAMED_ZIPMOD_BYTES.load(Ordering::Relaxed)).unwrap_or_else(|e| format!("SIZE_FAIL {e}")),
                    Err(_) => String::new(),
                };
                let line = format!("{}\t{verdict}\t{}\t{}\t{ratio:.4}\t{pack_len}\t{:.1}\t{detail}\t{size}\n", card.display(), d(&live), d(&closed), t0.elapsed().as_secs_f64());
                print!("OKCARDV {line}");
                let _ = out.write_all(line.as_bytes());
            }
        }
        "pack-trim" => {
            // pack-trim <lib> <OK card> <out>: the same card with a pack holding only what opening it reads (every
            //   outfit) plus the models its index names (trim_card_pack). For the whole cards exported from bred
            //   children, whose pack is the union of their ancestors' -- Docs/OK_BREEDING.md.
            let lib = lib.ok_or("library directory required")?;
            let card = PathBuf::from(args.get(2).ok_or("card required")?);
            let out = PathBuf::from(args.get(3).ok_or("output required")?);
            let bytes = std::fs::read(&card).map_err(|e| format!("{}: {e}", card.display()))?;
            let (made, before, after) = trim_card_pack(&lib, &bytes)?;
            std::fs::write(&out, &made).map_err(|e| format!("{}: {e}", out.display()))?;
            println!("OKPACKTRIM {} records {before} -> {after}\tcard {} -> {} bytes\t-> {}",
                card.display(), bytes.len(), made.len(), out.display());
        }
        "reencode-pack" => {
            // reencode-pack <OK card> <out>: the same card with its okLc written again by this build (independent
            // frames, decoded in parallel on open); records, answers and identity unchanged.
            let bytes = std::fs::read(args.get(1).ok_or("card required")?).map_err(|e| e.to_string())?;
            let out = extend_card_pack(&bytes, crate::okstrict::Additions::default())?;
            std::fs::write(args.get(2).ok_or("output required")?, out).map_err(|e| e.to_string())?;
        }
        "part-list" => {
            // part-list <lib> <card> [outfit]: what this card actually assembles, one line a part
            //   (`PARTLIST <idx> <role> <name>`), from the card plus the shared library only.
            // Why it exists (2026-12-11): `OKSTRICT ok` says every outfit opened and `parts=` says how many came
            // out, but neither says WHICH -- and a card whose pack was stripped opens `ok` with five parts gone.
            // Naming them decides the shape of the fix: a part the shared library should have answered is a second,
            // worse defect; a part that lives only in the card's own pack means the stripped card was never a
            // complete card and only the gate is at fault. Two runs and a diff name them.
            let lib = lib.ok_or("library directory required")?;
            let outfit: i32 = args.get(3).and_then(|v| v.parse().ok()).unwrap_or(0);
            std::env::set_var("OK_NOCACHE", "1");
            // `@<file>`: one card path a line. A card path with CJK folders does not survive a Windows command
            // line another process builds (the exe is handed mojibake), and a before/after over a hundred cards
            // is one process instead of a hundred (2026-12-17).
            let cards: Vec<PathBuf> = match args.get(2).and_then(|a| a.strip_prefix('@')) {
                Some(list) => std::fs::read_to_string(list).map_err(|e| format!("{list}: {e}"))?
                    .lines().map(str::trim).filter(|l| !l.is_empty()).map(PathBuf::from).collect(),
                None => vec![PathBuf::from(args.get(2).ok_or("card required")?)],
            };
            for card in &cards {
            let card = card.clone();
            // `--reader`: **the entry the reader itself uses**, and the only arm whose numbers describe the
            // product. `FOkSession::Open` (KKRustExtract.cpp) does two things: `OKPrepareCardEnvironment` points
            // OK_BASE_LIBRARY at `Content/IndependentResources/base_v1` when it is empty, then
            // `ok_session_open(game_root, card, outfit)` -> `ffi::session_open` -> `oklib::open_original_card`.
            // Note what it does NOT pass: a library argument. Every other arm here hands the library in as a
            // parameter and gets a different configuration, which is how one night produced three part counts for
            // one card (43 with the game as root, 30 under OK_READER_LIB, and the product's own, unmeasured).
            // `OK_READER_LIB` was the worst of them -- the name said reader and the call passed the library in as
            // the *game* root -- so it is gone rather than left to mislead the next person (2026-12-18).
            let session = if args.iter().any(|a| a == "--reader") {
                std::env::set_var("OK_BASE_LIBRARY", &lib);
                // Say which roots this open is on, so a reading can never again be attributed to the wrong one.
                println!("PARTLISTROOTS game={} OK_BASE_LIBRARY={} card_dir={} fallback_installation={}",
                    game.display(), lib.display(),
                    card.parent().unwrap_or(std::path::Path::new("")).display(),
                    crate::gamefs::fallback_installation().map_or("(none)".to_owned(), |p| p.display().to_string()));
                let opened = match crate::oklib::open_original_card(game, &card, outfit) {
                    Some(result) => result,
                    None => Err("the reader's own entry declined this card: open_original_card takes original \
                        cards only (an OK card or a portable pack goes down another path)".to_owned()),
                };
                // **After** the open, because the open is what mounts the fallback: printed before it, the line
                // above says `(none)` for every card and invites exactly the wrong conclusion (2026-12-18).
                let (zips, card_dirs) = crate::gamefs::fallback_summary();
                println!("PARTLISTMOUNT fallback_installation={} named_zipmods={zips} card_dirs={card_dirs} \
                    zipmod_data_used={} say={}",
                    crate::gamefs::fallback_installation().map_or("(none)".to_owned(), |p| p.display().to_string()),
                    crate::gamefs::fallback_used(), crate::oklib::LAST_OPEN.lock().unwrap());
                opened
            } else {
                crate::session::open(&lib, Some(&card), outfit)
            };
            let session = match session {
                Ok(s) => s,
                Err(e) => { println!("PARTLISTCARD {} outfit={outfit} error={e}", card.display()); continue; }
            };
            // `recorded` is what the card's own `okLb` says a strict open of outfit 0 assembled, `?` when the card
            // was written before that number was recorded. Printing both makes the preservation gate observable:
            // `parts` below `recorded` is exactly what a save of this card now refuses to write.
            let recorded = crate::oklib::library_card_parts(&std::fs::read(&card).unwrap_or_default())
                .map_or_else(|| "?".to_owned(), |n| n.to_string());
            println!("PARTLISTCARD {} outfit={outfit} parts={} recorded={recorded}", card.display(), session.parts.len());
            for (i, p) in session.parts.iter().enumerate() {
                // **What the part's own material calls its shader, and `-` when it has no material at all.** That is
                // the value UE reads out of `ok_part_material_metadata` to choose a shared material family, and a
                // part with no material arrives there as `shader "?"`: in a cooked build that used to mean the part
                // was left out, so a head with no materials came out as a black face (2026-12-17). Printing it here
                // is what turns "the face is black" into "these N parts carry no material".
                let shader = p.source_material.as_ref().map(|m| m.shader.as_str()).unwrap_or("-");
                // **Does this half say it should be drawn?** With every garment state kept, a part of a state she
                // is not in travels with us and the host asks us whether to show it (`ok_session_clothes_parts_shown`
                // -> `state_nodes_shown`). Printing the same answer here says which side a wrongly drawn part is on:
                // `shown=0` and still visible is the host's bug, `shown=1` is ours (2026-12-17). `why=` is
                // `ok_part_no_material_reason`, so "no material" and "not to be drawn" are never read as one thing.
                let shown = crate::unity::clothes_states::state_nodes_shown(&p.runtime_textures, &[0; 9]) as u8;
                let why = crate::unity::clothes_states::source_material_kind(&p.runtime_textures);
                // Where the part is, in metres, so a shape seen in a photograph can be matched to a part without
                // guessing from its name: `y=0.12..0.87 |x|<0.12` is a cloth hanging to the ankles, and that is a
                // different part from the one whose name happens to contain the word for the garment (2026-12-17,
                // a black board between a character's legs). Skinned positions when they exist, else the rest pose.
                let pts: &[[f32; 3]] = if p.positions.is_empty() { &p.rest_positions } else { &p.positions };
                let span = |axis: usize| {
                    let lo = pts.iter().map(|v| v[axis]).fold(f32::INFINITY, f32::min);
                    let hi = pts.iter().map(|v| v[axis]).fold(f32::NEG_INFINITY, f32::max);
                    if pts.is_empty() { "-".to_string() } else { format!("{lo:.3}..{hi:.3}") }
                };
                let bbox = format!("x={} y={} z={}", span(0), span(1), span(2));
                // `OK_DIAG`: what decides this part's colour -- its texture slots, its `_Color`-family values and
                // the average colour of the picture we actually carry for it. "The part is black" and "the part has
                // no colour data" are different findings, and only the second one is ours to fix (2026-12-17).
                if std::env::var_os("OK_DIAG").is_some() {
                    let avg = |png: Option<&Vec<u8>>| match png.and_then(|b| crate::texture_bake::png_mean(b)) {
                        Some(m) => format!("rgba={:.3},{:.3},{:.3},{:.3}", m[0], m[1], m[2], m[3]),
                        None => png.map_or("no-png".into(), |b| format!("unreadable({} bytes)", b.len())),
                    };
                    let mat = p.source_material.as_ref();
                    let colors = mat.map(|m| {
                        let mut v: Vec<String> = m.colors.iter().map(|(k, c)|
                            format!("{k}={:.2},{:.2},{:.2},{:.2}", c[0], c[1], c[2], c[3])).collect();
                        v.sort(); v.join(" ")
                    }).unwrap_or_default();
                    // `geom=`: one hash over every vertex the part carries (rest positions, normals, uvs, indices,
                    // weights, bone indices), so two opens compared line by line agree to the vertex and not just
                    // to the bounding box (2026-12-22, decoding a bundle's meshes side by side).
                    let geom = {
                        use std::hash::Hasher;
                        let mut h = std::collections::hash_map::DefaultHasher::new();
                        for v in &p.rest_positions { for x in v { h.write_u32(x.to_bits()); } }
                        for v in &p.normals { for x in v { h.write_u32(x.to_bits()); } }
                        for v in &p.uvs { for x in v { h.write_u32(x.to_bits()); } }
                        for x in &p.indices { h.write_u32(*x); }
                        for v in &p.weights { for x in v { h.write_u32(x.to_bits()); } }
                        for v in &p.bone_idx { for x in v { h.write_u16(*x); } }
                        h.finish()
                    };
                    // `alpha=`: a `main_alpha` part's verdict (`session::native_alpha_verdict`: opaque, depth pass).
                    let alpha = p.source_material.as_ref().map(|m| format!("{:?}/{:?}",
                        m.floats.get("_OKNativeAlphaOpaque"), m.floats.get("_OKNativeAlphaDepth"))).unwrap_or_default();
                    println!("PARTCOLOR {i}\t{}\tslots={:?}\tmain={}\tgeom={geom:016x}\talpha={alpha}\tcolors={colors}", p.name,
                        mat.map(|m| m.tex_slots.iter().map(|(k, v)| format!("{k}:{v}")).collect::<Vec<_>>()).unwrap_or_default(),
                        avg(p.png.as_ref()));
                }
                println!("PARTLIST {i}\t{}\t{}\t{shader}\trend={}\tmat={}\tprop={}\tcname={}\tshown={shown}\twhy={why}\t{bbox}", p.role, p.name, p.source_renderer_names.join(","), p.source_material.as_ref().map(|m| m.name.as_str()).unwrap_or("-"), p.source_property.as_deref().unwrap_or("-"), p.name_c.to_string_lossy());
            }
            }
        }
        "pack-keys" => {
            // pack-keys <OK card>: what its okLc and okLt hold, one sorted line each (record keys with their value
            //   hashes, overlay files, archives and entries, answer keys): two conversions of a card are compared by it.
            let bytes = std::fs::read(args.get(1).ok_or("card required")?).map_err(|e| e.to_string())?;
            let mut lines = Vec::new();
            if let Some(chunk) = png_chunk(&bytes, PACK_CHUNK) {
                let raw = decode_card_pack_bytes(chunk)?;
                let pack: CardPack = bincode::deserialize(&raw).map_err(|e| e.to_string())?;
                for PackRecord(id, query, a, value) in &pack.records { lines.push(format!("record {} {query} {} {} bytes={}", hex(id), hex(a), hex(&hash16(value)), value.len())); }
                // `bytes=` and, for an index entry that names a model, `model=`: what a trim has to weigh (the records
                // are the payload, the index is metadata plus small files) and what it must not orphan (a kept index
                // entry whose model was dropped is a card that stops opening). Docs/OK_BREEDING.md.
                let describe = |e: &crate::gamefs::Entry| match e {
                    crate::gamefs::Entry::Data(d) => format!("bytes={}", d.len()),
                    crate::gamefs::Entry::Model(id, len) => format!("model={} bytes={len}", hex(id)),
                    crate::gamefs::Entry::Present(len) => format!("present bytes={len}"),
                    other => format!("{other:?}"),
                };
                for (k, e) in &pack.index.files { lines.push(format!("file {k} {} {}", hex(&hash16(&bincode::serialize(e).unwrap_or_default())), describe(e))); }
                for (k, d) in &pack.index.dirs { lines.push(format!("dir {k} {}", d.len())); }
                for (k, z) in &pack.index.zips {
                    lines.push(format!("zip {k} names={}", z.names.len()));
                    for (i, e) in &z.entries { lines.push(format!("entry {k} {i} {} {}", hex(&hash16(&bincode::serialize(e).unwrap_or_default())), describe(e))); }
                }
            }
            if let Some(table) = crate::tree_answers::parse(&bytes) {
                for ((kind, key), value) in table.iter() { lines.push(format!("answer {kind} {} {}", hex(key), hex(&hash16(value)))); }
            }
            lines.sort();
            for l in lines { println!("{l}"); }
        }
        "pack-diff" => {
            // pack-diff <lib> <card>: the original card from the library plus its zipmods, without and with the
            //   card pack being recorded; the sessions must be identical.
            let lib = lib.ok_or("library directory required")?;
            let card = PathBuf::from(args.get(2).ok_or("card required")?);
            let plain = with_zipmods(&lib, game, &card, || session_digest(&lib, &card))?;
            let work = lib.join("work").join("pack_diff");
            let recorded = with_zipmods(&lib, game, &card, || {
                begin_card_pack(&work)?;
                let r = session_digest(&lib, &card);
                end_card_pack()?;
                r
            })?;
            println!("plain {} parts={} / recording {} parts={}", plain.0, plain.1, recorded.0, recorded.1);
            let (a, b) = (crate::session::preview_json(&plain.2)?, crate::session::preview_json(&recorded.2)?);
            let parts = |v: &serde_json::Value| v["session"]["parts"].as_array().cloned().unwrap_or_default();
            let names = |v: &serde_json::Value| parts(v).iter().map(|p| p["name"].as_str().unwrap_or("").to_owned()).collect::<Vec<_>>();
            println!("only plain: {:?}", names(&a).into_iter().filter(|n| !names(&b).contains(n)).collect::<Vec<_>>());
            println!("only recording: {:?}", names(&b).into_iter().filter(|n| !names(&a).contains(n)).collect::<Vec<_>>());
            let mut out = Vec::new();
            diff_json(&a, &b, String::new(), &mut out);
            for line in out.iter().take(40) { println!("  {line}"); }
        }
        "kks-select" => {
            // kks-select <lib> <card list> <count>: original cards naming zipmods the library does not record
            //   (they exercise the zipmod fallback). Prints "<card>\t<zipmods outside the library>".
            let lib = lib.ok_or("library directory required")?;
            let list = std::fs::read_to_string(args.get(2).ok_or("card list required")?).map_err(|e| e.to_string())?;
            let count: usize = args.get(3).and_then(|v| v.parse().ok()).unwrap_or(10);
            ensure_library(&lib)?;
            let recorded = crate::gamefs::recorded_zip_names();
            let mut found = 0;
            for card in list.lines().map(str::trim).filter(|l| !l.is_empty()).map(PathBuf::from) {
                if found >= count { break; }
                let outside: Vec<String> = card_zipmods(game, &card).iter()
                    .filter_map(|z| z.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()))
                    .filter(|n| !recorded.contains(n)).collect();
                if outside.is_empty() { continue; }
                found += 1;
                println!("{}\t{}", card.display(), outside.join(" | "));
            }
        }
        "kks-verify" => {
            // kks-verify <lib> <card list>: original cards opened from the library plus their own zipmods
            //   (card directory, the game's mods/) against game mode (work/kks_verify.tsv).
            //   Columns: card, verdict, zipmod fallback used, library misses, seconds, detail.
            use std::io::Write;
            let lib = lib.ok_or("library directory required")?;
            let list = std::fs::read_to_string(args.get(2).ok_or("card list required")?).map_err(|e| e.to_string())?;
            let work = lib.join("work");
            std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
            let mut out = std::fs::OpenOptions::new().create(true).append(true).open(work.join("kks_verify.tsv")).map_err(|e| e.to_string())?;
            for card in list.lines().map(str::trim).filter(|l| !l.is_empty()).map(PathBuf::from) {
                let live = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| session_digest(game, &card))).unwrap_or_else(|_| Err("panic".into()));
                let t0 = std::time::Instant::now();
                let opened = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let s = open_with_zipmods(&lib, game, &card, 0)?;
                    let used = crate::gamefs::fallback_used();
                    let misses = active().map(|st| st.misses.load(Ordering::Relaxed)).unwrap_or(0);
                    Ok::<_, String>((hex(&hash16(&s.to_preview_bytes()?)), used, misses))
                })).unwrap_or_else(|_| Err("panic".into()));
                let seconds = t0.elapsed().as_secs_f64();
                let (misses0, used) = match &opened { Ok((_, u, m)) => (*m, *u), Err(_) => (0, false) };
                deactivate();
                crate::gamefs::deactivate();
                let verdict = match (&live, &opened) {
                    (Ok((a, _, _)), Ok((b, _, _))) if a == b => "MATCH",
                    (Ok(_), Ok(_)) => "DIFFERENT",
                    (Err(_), _) => "LIVE_ERROR",
                    (_, Err(_)) => "LIBRARY_ERROR",
                };
                let detail = match (&live, &opened) { (Err(e), _) | (_, Err(e)) => e.replace(['\t', '\n'], " "), _ => String::new() };
                let line = format!("{}\t{verdict}\t{used}\t{misses0}\t{seconds:.1}\t{detail}\n", card.display());
                print!("OKKKS {line}");
                let _ = out.write_all(line.as_bytes());
            }
        }
        "needs" | "verify" => {
            // needs <lib> <card list> <shard> <shards>: replay cards on the library and
            //   list the Unity sources they still need (needs_<shard>.txt) and query gaps.
            // verify <lib> <card list> <shard> <shards>: game-mode digest vs library digest
            //   and the OK card size for every card (verify_<shard>.tsv).
            let lib = lib.ok_or("library directory required")?;
            let list = std::fs::read_to_string(args.get(2).ok_or("card list required")?).map_err(|e| e.to_string())?;
            let shard: usize = args.get(3).and_then(|v| v.parse().ok()).unwrap_or(0);
            let shards: usize = args.get(4).and_then(|v| v.parse().ok()).unwrap_or(1).max(1);
            let cards: Vec<PathBuf> = list.lines().map(str::trim).filter(|l| !l.is_empty()).enumerate()
                .filter(|(i, _)| i % shards == shard).map(|(_, l)| PathBuf::from(l)).collect();
            let work = lib.join("work");
            std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
            if command == "needs" {
                ensure_library(&lib)?;
                let store = active().ok_or("library not active")?;
                for (n, card) in cards.iter().enumerate() {
                    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| session_digest(&lib, card)));
                    if n % 10 == 0 { println!("OKNEEDS {n}/{} missing={}", cards.len(), store.missing_list().len()); }
                    if !matches!(r, Ok(Ok(_))) { println!("OKNEEDS error {}", card.display()); }
                }
                let mut sources = BTreeMap::new();
                let mut gaps = Vec::new();
                for (what, count) in store.missing_list() {
                    let source = what.strip_prefix("GAMEFS read ").or_else(|| what.strip_prefix("GAMEFS zip-entry "))
                        .filter(|s| s.ends_with(".unity3d") || s.starts_with("abdata/") && !s.contains('.'));
                    // A query on a model with no file: its source was never converted.
                    // Every converted source has its directories: missing them means not converted.
                    let basic = ["texture_directory2", "prefab_directory"].iter().any(|q| what.starts_with(&format!("{q} ")));
                    let unconverted = what.split_whitespace().nth(1).and_then(id_from_hex).filter(|id| basic || !model_file(&lib, id).is_file());
                    match (source, unconverted) {
                        (Some(s), _) => { *sources.entry(s.to_owned()).or_insert(0u32) += count; }
                        (None, Some(id)) => { for s in crate::gamefs::labels_for_model(&id) { *sources.entry(s).or_insert(0u32) += count; } }
                        (None, None) => gaps.push(format!("{count}\t{what}")),
                    }
                }
                std::fs::write(work.join(format!("needs_{shard}.txt")), sources.keys().cloned().collect::<Vec<_>>().join("\n") + "\n").map_err(|e| e.to_string())?;
                std::fs::write(work.join(format!("gaps_{shard}.txt")), gaps.join("\n") + "\n").map_err(|e| e.to_string())?;
                println!("OKNEEDS done cards={} sources={} gaps={}", cards.len(), sources.len(), gaps.len());
            } else {
                use std::io::Write;
                let mut out = std::fs::OpenOptions::new().create(true).append(true).open(work.join(format!("verify_{shard}.tsv"))).map_err(|e| e.to_string())?;
                for card in &cards {
                    let live = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| session_digest(game, card))).unwrap_or_else(|_| Err("panic".into()));
                    // Library mode in a separate activation: replay never sees the game.
                    ensure_library(&lib)?;
                    let store = active().ok_or("library not active")?;
                    store.forget_models();
                    let miss0 = store.misses.load(Ordering::Relaxed);
                    let t0 = std::time::Instant::now();
                    let replay = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| session_digest(&lib, card))).unwrap_or_else(|_| Err("panic".into()));
                    let seconds = t0.elapsed().as_secs_f64();
                    let misses = store.misses.load(Ordering::Relaxed) - miss0;
                    let models: Vec<String> = store.touched().iter().map(id_hex).collect();
                    deactivate();
                    crate::gamefs::deactivate();
                    let original = std::fs::read(card).unwrap_or_default();
                    let ok_card = match &replay { Ok((digest, parts, _)) => library_card(&original, &serde_json::to_vec(&serde_json::json!({"format":"oklib-card","version":1,"digest":digest,"parts":parts,"models":models})).unwrap()).ok(), Err(_) => None };
                    let ratio = ok_card.as_ref().map(|c| c.len() as f64 / original.len().max(1) as f64).unwrap_or(0.);
                    let verdict = match (&live, &replay) {
                        (Ok((a, _, _)), Ok((b, _, _))) if a == b => "MATCH",
                        (Ok(_), Ok(_)) => "DIFFERENT",
                        (Err(_), _) => "LIVE_ERROR",
                        (_, Err(_)) => "LIBRARY_ERROR",
                    };
                    let detail = match (&live, &replay) { (Err(e), _) | (_, Err(e)) => e.replace(['\t', '\n'], " "), _ => String::new() };
                    let line = format!("{}\t{verdict}\t{misses}\t{seconds:.1}\t{ratio:.4}\t{}\t{detail}\n", card.display(), models.len());
                    print!("OKVERIFY {line}");
                    let _ = out.write_all(line.as_bytes());
                }
            }
        }
        "kkex" => match args.get(2) {
            Some(plugin) => crate::okclothes::probe_plugin(&lib.ok_or("file required")?, plugin)?,
            None => crate::okclothes::probe(&lib.ok_or("file required")?)?,
        },
        // clothes-accessories <card | coordinate card | .okclothes>: each outfit's accessory slots (inspection).
        "clothes-accessories" => crate::okclothes::probe_accessories(&lib.ok_or("file required")?)?,
        "clothes-import" => {
            // clothes-import <coordinate card> <out.okclothes>
            let input = PathBuf::from(args.get(1).ok_or("coordinate card required")?);
            let out = PathBuf::from(args.get(2).ok_or("output required")?);
            let original = std::fs::read(&input).map_err(|e| e.to_string())?;
            let (clothes, thumb) = crate::okclothes::import_coordinate(&original)?;
            let bytes = clothes.to_bytes(&thumb)?;
            let ratio = bytes.len() as f64 / original.len() as f64;
            println!("OKCLOTHES import {} -> {} bytes={} original={} ratio={ratio:.4} dropped={:?}", input.display(), out.display(), bytes.len(), original.len(), clothes.dropped);
            let passed = ratio <= 1.10;
            // The write waits for the rule, for the same reason the OK card one does
            // (`conversion_output_path`): a refused conversion must not leave a plausible product.
            let written = conversion_output_path(&out, passed);
            std::fs::write(&written, &bytes).map_err(|e| e.to_string())?;
            if !passed {
                println!("OKCLOTHES refused: the bytes went to {} -- that file is NOT an okclothes, and \
                    nothing was written to {}", written.display(), out.display());
                return Err(format!("okclothes is {:.1}% of the coordinate card (limit 110%)", ratio * 100.));
            }
        }
        "clothes-export" => {
            // clothes-export <card> <outfit> <out.okclothes>
            let card = PathBuf::from(args.get(1).ok_or("card required")?);
            let outfit: usize = args.get(2).and_then(|v| v.parse().ok()).ok_or("outfit required")?;
            let out = PathBuf::from(args.get(3).ok_or("output required")?);
            let original = std::fs::read(&card).map_err(|e| e.to_string())?;
            let (clothes, thumb) = crate::okclothes::export_outfit(&original, outfit)?;
            let bytes = clothes.to_bytes(&thumb)?;
            std::fs::write(&out, &bytes).map_err(|e| e.to_string())?;
            println!("OKCLOTHES export {} outfit={outfit} -> {} bytes={}", card.display(), out.display(), bytes.len());
        }
        "clothes-wear" => {
            // clothes-wear <card> <okclothes> <outfit> <out card> [--clothes-only | --all]: as the card reader wears it
            // (an OK card gets the outfit's pack, is sealed and made again; OK_BASE_LIBRARY names the library). Her hair
            // and head accessories stay unless --all; --clothes-only keeps all her accessories.
            let card = PathBuf::from(args.get(1).ok_or("card required")?);
            let clothes = PathBuf::from(args.get(2).ok_or("okclothes required")?);
            let outfit: usize = args.get(3).and_then(|v| v.parse().ok()).ok_or("outfit required")?;
            let out = PathBuf::from(args.get(4).ok_or("output required")?);
            let scope = match args.get(5).map(String::as_str) {
                Some("--clothes-only") => crate::okclothes::WearScope::ClothesOnly,
                Some("--all") => crate::okclothes::WearScope::All,
                _ => crate::okclothes::WearScope::KeepHair,
            };
            let summary = crate::okclothes::file::wear_into(None, game, &card, &clothes, outfit, scope, &out)?;
            println!("OKCLOTHES {summary} -> {}", out.display());
        }
        "breed" => {
            // breed <mother card> <father card> <seed> <out card>: the child as the card reader makes her (an OK card
            // parent makes her an OK card: both packs and answers, sealed and made again; OK_BASE_LIBRARY names the library).
            let mother = PathBuf::from(args.get(1).ok_or("mother card required")?);
            let father = PathBuf::from(args.get(2).ok_or("father card required")?);
            let seed: u64 = args.get(3).and_then(|v| v.parse().ok()).ok_or("seed required (a whole number)")?;
            let out = PathBuf::from(args.get(4).ok_or("output required")?);
            // (a fifth argument `whole`: she carries everything instead of depending on her parents' cards)
            let depend = args.get(5).map(String::as_str) != Some("whole");
            let summary = crate::breed::file::breed_into_with(None, game, &mother, &father, seed, &out, depend)?;
            println!("OKBREED {summary} -> {}", out.display());
        }
        "hair-put" => {
            // hair-put <card> <cards_seed*.json|-> <out card>: HairDeck hair kept in the card (`okHk`), as the
            // reader's 頭髮 › HairDeck page and breeding do it (`FOkSession::CardHairDeck`); `-` takes it back off.
            let card = PathBuf::from(args.get(1).ok_or("card required")?);
            let cards = args.get(2).map(String::as_str).ok_or("hair cards json required (or `-`)")?;
            let out = PathBuf::from(args.get(3).ok_or("output required")?);
            let opts = match args.get(4) { Some(o) => serde_json::from_str(o).map_err(|e: serde_json::Error| e.to_string())?, None => Default::default() };
            let summary = crate::portable::hairdeck::put_into_card(&card, (cards != "-").then(|| Path::new(cards)), &opts, &out)?;
            println!("OKHAIRPUT {summary} -> {}", out.display());
        }
        "outfits-check" => {
            // outfits-check <card>...: open EVERY saved outfit of each card, one after another, as the reader does
            // when the player clicks through her coordinates. `strict-check` only asks whether the card's answers
            // cover its outfits and `hair-check` opens outfit 0 alone, so neither says whether outfit 5 really draws
            // -- and neither reads a model, so `OK_PACK_USED` stays empty under them. This is also how the used set
            // of a whole card's pack is totalled over all her outfits (Docs/OK_BREEDING.md, the pack-trimming
            // measurement): run it with `OK_PACK_USED=<file>` and `sort -u` the file.
            let mut failed = 0;
            for name in &args[1..] {
                let card = PathBuf::from(name);
                let bytes = match std::fs::read(&card) { Ok(b) => b, Err(e) => { failed += 1; println!("OKOUTFITS fail\t{}\t{e}", card.display()); continue } };
                let count = match crate::card::parse_card_bytes_mode(&bytes, 0, false) {
                    Ok(info) => info.coordinate_count,
                    Err(e) => { failed += 1; println!("OKOUTFITS fail\t{}\tcard not read: {e}", card.display()); continue }
                };
                let mut parts = Vec::new();
                let mut bad = Vec::new();
                for outfit in 0..count {
                    let t0 = std::time::Instant::now();
                    // An OK card opens from the library alone; an original card from the game and its zipmods (as hair-check).
                    let opened = (|| -> Result<crate::session::OkSession, String> {
                        match open_original_card(game, &card, outfit as i32) {
                            Some(r) => r,
                            None => crate::session::open(&configured_library().ok_or("OK base library not configured")?, Some(&card), outfit as i32),
                        }
                    })();
                    match opened {
                        // A visible part, not just "no error": an outfit that opens with nothing drawn is a failure
                        // the player sees as an invisible character.
                        Ok(s) => {
                            let visible = s.parts.iter().filter(|p| p.render_visible).count();
                            parts.push(visible);
                            // One reading per outfit, so a walk can tell "outfit 0 is empty, her clothes are in
                            // another one" from "no outfit of hers has hair" (2026-12-17).
                            println!("{}", parts_reading(game, &card, Some(outfit as i32), Some(&s),
                                crate::portable::hairdeck::visible_hair_parts(&s).len(), t0.elapsed().as_secs_f64()));
                            if visible == 0 { bad.push(format!("outfit {outfit}: opened with no visible part")); }
                        }
                        Err(e) => {
                            parts.push(0);
                            println!("{}", parts_reading(game, &card, Some(outfit as i32), None, 0, t0.elapsed().as_secs_f64()));
                            bad.push(format!("outfit {outfit}: {e}"));
                        }
                    }
                }
                if bad.is_empty() {
                    println!("OKOUTFITS ok\t{}\toutfits={count}\tvisible parts={}", card.display(),
                        parts.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(","));
                } else {
                    failed += 1;
                    // Same hint as strict-check: a trimmed pack opened against another library looks like missing parts.
                    let hint = configured_library().and_then(|lib| trim_note(&bytes, &lib))
                        .map(|n| format!("\t{n}")).unwrap_or_default();
                    println!("OKOUTFITS fail\t{}\toutfits={count}\t{}{hint}", card.display(), bad.join("; "));
                }
            }
            println!("OKOUTFITSALL cards={} failed={failed}", args.len() - 1);
            if failed > 0 { std::process::exit(1); }
        }
        "absent-mods" => {
            // absent-mods <card>...: the list the reader shows under 「已載入3D，但缺少 N 個 mod」, exactly as the
            // reader asks for it (`ok_card_absent_mods` -> `card_absent_mods`). The open's own `item missing` lines
            // are a different question (what a part could not be drawn from) and were being read as if they were
            // this one: the reader listed 1 mod for card 01 while the open reported 13 (B 線 2026-12-04). One line
            // per card so both can be compared side by side.
            for name in &args[1..] {
                let card = PathBuf::from(name);
                match card_absent_mods(game, &card) {
                    Ok(absent) => println!("OKABSENT ok\t{}\tcount={}\t{}", card.display(), absent.len(), absent.join(" ")),
                    Err(e) => println!("OKABSENT fail\t{}\t{e}", card.display()),
                }
            }
        }
        "me-tex" => {
            // me-tex <card>...: every MaterialEditor texture override a card carries, with **the pixel the game
            // branches on**. KK's MaterialEditor converts a normal-map override with one of two shaders, chosen by
            // `IsUncompressedNormalMap(tex)`, which is `Approximately(GetPixel(0,0).a, 1)` -- pixel (0,0) alone
            // (kk_decomp `MaterialEditorPluginBase.cs:330`, `MaterialEditorPlugin.cs:533`). So "is this map opaque"
            // is not a property of the image but of one pixel, and a card's patches can only be attributed with that
            // number in hand. `a00` is that alpha, `opaque` whether every pixel is opaque (what our own conversion
            // looks at), and `sha` the first 8 hex of the payload so the same override is recognised across cards.
            for name in &args[1..] {
                let card = PathBuf::from(name);
                match crate::card::parse_card(&card) {
                    Err(e) => println!("OKMETEX fail\t{}\t{e}", card.display()),
                    Ok(info) => {
                        let mut keys: Vec<_> = info.me_tex.iter().collect();
                        keys.sort_by_key(|((ot, coord, slot, mat, prop), _)| (*ot, *coord, *slot, mat.clone(), prop.clone()));
                        println!("OKMETEX ok\t{}\tcount={}", card.display(), keys.len());
                        for ((ot, coord, slot, mat, prop), png) in keys {
                            let image = crate::teximg::load_from_memory(png).ok().map(|i| i.to_rgba8());
                            let (w, h, a00, opaque) = match image.as_ref() {
                                // A decode failure prints as a failure, never as a number: a parse that cannot read
                                // the pixel must not come out looking like "alpha 0" (AGENTS.md).
                                None => (0, 0, -1i32, "undecodable".to_owned()),
                                Some(im) => (im.width(), im.height(), i32::from(im.get_pixel(0, 0)[3]),
                                    im.pixels().all(|p| p[3] == 255).to_string()),
                            };
                            // **The red channel, because that is what the normal-map conversion writes.**
                            // MaterialEditor's `normal_convert` is `(1, g, b, a)` -- it sets R to 1 and passes the
                            // rest through (`clothes_texture.rs:481`). So on a payload whose R is ALREADY 255 that
                            // conversion is the identity, and a slot the original converts comes out byte-identical
                            // to a slot it does not -- which is exactly what B line measured for `_NormalMap` vs
                            // `_NormalMapForMatCap`. `allR255` is therefore the single reading that says whether
                            // "the original converted one of them" is observable at all.
                            // Printed with the count, so "all 255" can never be a zero-pixel vacuous truth.
                            let red = match image.as_ref() {
                                None => "undecodable".to_owned(),
                                Some(im) => {
                                    let n = im.pixels().len();
                                    let r255 = im.pixels().filter(|p| p[0] == 255).count();
                                    format!("allR255={} r255={r255}/{n} r00={}",
                                        r255 == n && n > 0, im.get_pixel(0, 0)[0])
                                }
                            };
                            // FNV-1a over the payload: only to recognise the same override on another card.
                            let sha = format!("{:016x}", png.iter().fold(0xcbf2_9ce4_8422_2325u64,
                                |h, b| (h ^ u64::from(*b)).wrapping_mul(0x1000_0000_01b3)));
                            println!("  OKMETEX1 object={ot} coord={coord} slot={slot} material={mat} property={prop} \
                                bytes={} {w}x{h} a00={a00} allOpaque={opaque} {red} crc={sha}", png.len());
                        }
                        // **The non-texture overrides too, with their values.** A card's MaterialEditor edits are not
                        // only pictures: a float, a colour, a swapped shader or a switched-off renderer changes the
                        // draw just as much, and a list of textures alone cannot say "these five cards share exactly
                        // this set" -- which is the only question this arm exists to answer. Same key shape as the
                        // textures above, so one sort lines the two up.
                        let mut floats: Vec<_> = info.me_float.iter().collect();
                        floats.sort_by_key(|((ot, c, s, m, p), _)| (*ot, *c, *s, m.clone(), p.clone()));
                        for ((ot, c, s, m, p), v) in floats {
                            println!("  OKMEVAL object={ot} coord={c} slot={s} material={m} property={p} float={v}");
                        }
                        let mut colors: Vec<_> = info.me_color.iter().collect();
                        colors.sort_by_key(|((ot, c, s, m, p), _)| (*ot, *c, *s, m.clone(), p.clone()));
                        for ((ot, c, s, m, p), v) in colors {
                            println!("  OKMEVAL object={ot} coord={c} slot={s} material={m} property={p} \
                                color={},{},{},{}", v[0], v[1], v[2], v[3]);
                        }
                        let mut shaders: Vec<_> = info.me_shader.iter().collect();
                        shaders.sort_by_key(|((ot, c, s, m), _)| (*ot, *c, *s, m.clone()));
                        for ((ot, c, s, m), (shader, queue)) in shaders {
                            println!("  OKMESHADER object={ot} coord={c} slot={s} material={m} shader={shader} \
                                queue={}", queue.map_or_else(|| "-".to_owned(), |q| q.to_string()));
                        }
                        for (state, set) in [("off", &info.me_renderer_off), ("on", &info.me_renderer_on)] {
                            let mut rows: Vec<_> = set.iter().collect();
                            rows.sort();
                            for (ot, c, s, renderer) in rows {
                                println!("  OKMEREND object={ot} coord={c} slot={s} renderer={renderer} state={state}");
                            }
                        }
                        println!("  OKMETEX2 textures={} floats={} colors={} shaders={} renderers={}",
                            info.me_tex.len(), info.me_float.len(), info.me_color.len(), info.me_shader.len(),
                            info.me_renderer_off.len() + info.me_renderer_on.len());
                    }
                }
            }
        }
        "hair-check" => {
            // hair-check <card>...: open each card as the reader does (her own HairDeck hair, `okHk`, put on) and
            // require a visible hair part a cooked game can draw. A bred child whose hair the package dropped looked
            // right in the editor and was bald in the package (2026-11-25, Docs/OK_BREEDING.md), so this is the step
            // that has to fail when breeding breaks: the packaging self-check breeds two of the package's own cards
            // and runs it on the child.
            let mut failed = 0;
            for name in &args[1..] {
                let card = PathBuf::from(name);
                // **One line per card for the全量 walk** (the coordinator, 2026-12-17). `part-list` cannot stand in
                // for it: that command opens with the library as the game root, so the player's `mods/` is not
                // mounted and what it counts is not what the reader draws. This is the same open the reader does.
                let mut parts_line = String::new();
                let t0 = std::time::Instant::now();
                // The reading, from this very open. `acc_hair` counts the visible accessories whose own name says
                // they are hair: a card that wears its hair as an accessory reads `hair=0` (that is `hair-check`'s
                // verdict, and it stays strict) while the reader draws hair, and the walk has to tell the two apart.
                let reading = |s: &crate::session::OkSession, hair: usize, line: &mut String| {
                    *line = parts_reading(game, &card, None, Some(s), hair, t0.elapsed().as_secs_f64());
                    if let Some(head) = head_mesh_line(&card, s) { println!("{head}"); }
                };
                let result = (|| -> Result<String, String> {
                    let bytes = std::fs::read(&card).map_err(|e| e.to_string())?;
                    // An OK card opens from the library alone; an original card from the game and its zipmods.
                    let mut s = match open_original_card(game, &card, 0) {
                        Some(r) => r?,
                        None => crate::session::open(&configured_library().ok_or("OK base library not configured")?, Some(&card), 0)?,
                    };
                    let deck = crate::portable::hairdeck::apply_card(&mut s, &card, &bytes)?;
                    // Her hair is a hair part, or an accessory that is not one of the accessories that are not hair
                    // (`non_hair_accessory_parts`: the same rule the HairDeck picture goes by, so a mod hair drawn
                    // with an item shader counts -- Jeanne's is, and the narrower "shader kind 1 or 10" test called
                    // her bald).
                    let hair: Vec<&crate::session::SessionPart> = crate::portable::hairdeck::visible_hair_parts(&s)
                        .into_iter().map(|i| &s.parts[i]).collect();
                    // **The reading goes out before the verdict.** A card whose hair is worn as an accessory fails
                    // `hair-check` (that verdict is the packaging and breeding gate, and it is not relaxed here), but
                    // she did open, with a head, a body and her parts: printing zeros for her reads as "nothing
                    // opened" and makes about one card in ten of the walk look like a failed open (2026-12-17).
                    reading(&s, hair.len(), &mut parts_line);
                    if hair.is_empty() {
                        let seen: Vec<String> = s.parts.iter().filter(|p| p.render_visible && p.role == "accessory")
                            .map(|p| format!("{} (kind {})", p.name, p.shader_kind)).collect();
                        return Err(format!("no visible hair part (she is bald); visible accessories: {}",
                            if seen.is_empty() { "none".into() } else { seen.join(", ") }));
                    }
                    if deck.is_some() && !hair.iter().any(|p| p.name.starts_with("Tripo_")) {
                        return Err("her card carries HairDeck hair (okHk) but no part of it is visible".into());
                    }
                    let text = hair.iter().map(|p| format!("{} ({}, kind {}, {}{}, {} tris)", p.name, p.role, p.shader_kind, p.blend, if p.unlit { ", unlit" } else { "" }, p.indices.len() / 3))
                        .collect::<Vec<_>>().join("; ");
                    // How the hair sits on this head, so "the hair is the wrong size" can be read off a card instead of
                    // a screenshot: the fit the hair was placed with, and the hair's extent against the head's.
                    let span = |ps: &[[f32; 3]]| ps.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(mut a, mut b), p| {
                        for i in 0..3 { a[i] = a[i].min(p[i]); b[i] = b[i].max(p[i]); } (a, b) });
                    let mut extra = String::new();
                    if let Some(fit) = deck.as_ref().and_then(|d| d.get("fit")) {
                        extra += &format!("; fit scale={:.4} cranium_half_x={:.4}", fit["scale"].as_f64().unwrap_or(0.0), fit["cranium_half_x"].as_f64().unwrap_or(0.0));
                    }
                    if let (Some(head), Some(deck_part)) = (s.parts.iter().find(|p| p.role == "head" && !p.positions.is_empty()),
                        s.parts.iter().find(|p| p.render_visible && p.name.starts_with("Tripo_") && !p.positions.is_empty())) {
                        let (ha, hb) = span(&head.positions);
                        let (da, db) = span(&deck_part.positions);
                        extra += &format!("; head x[{:.3},{:.3}] y[{:.3},{:.3}] z[{:.3},{:.3}]; hair x[{:.3},{:.3}] y[{:.3},{:.3}] z[{:.3},{:.3}]; width ratio {:.3}",
                            ha[0], hb[0], ha[1], hb[1], ha[2], hb[2], da[0], db[0], da[1], db[1], da[2], db[2],
                            (db[0] - da[0]) / (hb[0] - ha[0]).max(1e-6));
                    }
                    Ok(text + &extra)
                })();
                // A card that did not open is still a row: a walk that reads only the cards that worked cannot
                // tell "nothing failed" from "the failures left no line".
                if parts_line.is_empty() {
                    parts_line = format!("OKPARTS\t{}\thead=0\tbody=0\thair=0\tparts=0\tseconds={:.2}\tabsent=\tbody_default=0",
                        card.display(), t0.elapsed().as_secs_f64());
                }
                println!("{parts_line}");
                // The open itself no longer fails on an unanswered question (the card draws her without those parts,
                // okstrict::report_open_gaps). **This check still has to**: a gap is a conversion bug, and this is one
                // of the tools that is here to find them.
                let gaps = crate::okstrict::take_open_gaps();
                match result {
                    _ if !gaps.is_empty() => {
                        failed += 1;
                        // The kinds, not just the list: which recording hole to close first is a count by kind.
                        println!("OKGAPKINDS\t{}\t{}\t{}", card.display(), gaps.len(), crate::okstrict::gap_kinds(&gaps));
                        println!("OKHAIRCHECK fail\t{}\t{}", card.display(), crate::okstrict::failure(&card, &gaps));
                    }
                    Ok(text) => println!("OKHAIRCHECK ok\t{}\t{text}", card.display()),
                    Err(e) => { failed += 1; println!("OKHAIRCHECK fail\t{}\t{e}", card.display()); }
                }
            }
            if failed > 0 { return Err(format!("{failed} card(s) have no hair a cooked game would draw")); }
        }
        "breed-export" => {
            // breed-export <child card> <out card>: a child that depends on her parents written as a whole card.
            let card = PathBuf::from(args.get(1).ok_or("child card required")?);
            let out = PathBuf::from(args.get(2).ok_or("output required")?);
            let summary = crate::breed::file::export_into(None, game, &card, &out)?;
            println!("OKBREEDEXPORT {summary} -> {}", out.display());
        }
        "clothes-test" => {
            // clothes-test <work dir> <card> [outfit]: export -> wear back -> same session.
            let work = lib.ok_or("work directory required")?;
            std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
            let card = PathBuf::from(args.get(2).ok_or("card required")?);
            let outfit: usize = args.get(3).and_then(|v| v.parse().ok()).unwrap_or(0);
            let original = std::fs::read(&card).map_err(|e| e.to_string())?;
            let (clothes, thumb) = crate::okclothes::export_outfit(&original, outfit)?;
            let packed = clothes.to_bytes(&thumb)?;
            let clothes = crate::okclothes::OkClothes::from_bytes(&packed)?;
            let (worn, dropped) = crate::okclothes::wear(&original, &clothes, outfit)?;
            let worn_path = work.join(format!("{}.worn.png", card_key(&card)));
            std::fs::write(&worn_path, &worn).map_err(|e| e.to_string())?;
            let a = crate::session::open(game, Some(&card), outfit as i32)?.to_preview_bytes()?;
            let b = crate::session::open(game, Some(&worn_path), outfit as i32)?.to_preview_bytes()?;
            let verdict = if a == b { "MATCH" } else { "DIFFERENT" };
            if a != b { let _ = std::fs::write(work.join("a.okpreview"), &a); let _ = std::fs::write(work.join("b.okpreview"), &b); }
            println!("OKCLOTHES test {} outfit={outfit} {verdict} okclothes={} card={} dropped={dropped:?}", card.display(), packed.len(), original.len());
        }
        "seal" => {
            // seal <lib> <OK card>... [--out DIR]: make each OK card open from its own data and the shared resources
            // only (okstrict.rs): okLt answers, the third-party data it reads from the library copied into its okLc.
            // In place, or written to DIR. One card per process is the reliable check (strict-check).
            let lib = lib.ok_or("library directory required")?;
            let (mut cards, mut out_dir) = (Vec::new(), None);
            let mut rest = args[2..].iter();
            while let Some(a) = rest.next() {
                if a == "--out" { out_dir = Some(PathBuf::from(rest.next().ok_or("--out needs a directory")?)); } else { cards.push(PathBuf::from(a)); }
            }
            let mut failed = 0;
            for card in cards {
                let t = std::time::Instant::now();
                let made = std::fs::read(&card).map_err(|e| e.to_string()).and_then(|bytes| {
                    if !is_library_card(&card) { return Err("not an OK card".into()); }
                    let (out, summary) = seal_card(&lib, &bytes)?;
                    let target = match &out_dir { Some(d) => d.join(card.file_name().unwrap_or_default()), None => card.clone() };
                    let temp = target.with_extension("png.seal-tmp");
                    std::fs::write(&temp, &out).map_err(|e| e.to_string())?;
                    std::fs::rename(&temp, &target).map_err(|e| e.to_string())?;
                    Ok((bytes.len(), out.len(), summary))
                });
                match made {
                    Ok((before, after, summary)) => println!("OKSEAL ok\t{}\t{before} -> {after} bytes\t{summary}\t{:.1}s", card.display(), t.elapsed().as_secs_f64()),
                    Err(e) => { failed += 1; println!("OKSEAL error\t{}\t{e}", card.display()); }
                }
            }
            if failed > 0 { return Err(format!("{failed} card(s) failed")); }
        }
        "set-identity" => {
            // set-identity <old card> <new card> <out>: <new card> with <old card>'s identity (`okId`, or the hash an
            // unmarked card is known by). A card remade from its original keeps who she was (2026-12-01: C034 remade
            // for the pantyhose its pack recorded wrong; `reseal` only adds missing answers and cannot seal strict
            // cards that ask the mods tree, Docs/OK_BASE_LIBRARY_PLAN.md).
            let old = std::fs::read(args.get(1).ok_or("old card required")?).map_err(|e| e.to_string())?;
            let new = std::fs::read(args.get(2).ok_or("new card required")?).map_err(|e| e.to_string())?;
            let out = PathBuf::from(args.get(3).ok_or("output required")?);
            let id = card_identity(&old).ok_or("old card has no identity")?;
            let made = with_card_identity(&new, &id)?;
            if card_identity(&made).as_deref() != Some(id.as_str()) { return Err("identity did not carry over".into()); }
            std::fs::write(&out, &made).map_err(|e| format!("{}: {e}", out.display()))?;
            println!("OKIDENTITY {id} -> {}", out.display());
        }
        "seal-step" => {
            // seal-step <lib> answers|complete <in> <out>: one step of seal_card, run in a process of its own.
            let lib = lib.ok_or("library directory required")?;
            let (step, input, output) = (args.get(2).ok_or("step required")?, args.get(3).ok_or("input required")?, args.get(4).ok_or("output required")?);
            match std::fs::read(input).map_err(|e| e.to_string()).and_then(|bytes| seal_step(&lib, step, &bytes)) {
                Ok((out, summary)) => {
                    std::fs::write(output, &out).map_err(|e| e.to_string())?;
                    println!("OKSEALSTEP {summary}");
                }
                Err(e) => { println!("OKSEALSTEP error {step}: {e}"); return Err(e); }
            }
        }
        "guid" => {
            // guid <library> <GUID>...: which archive the index answers with, **through the open's own lookup**, so a question
            // about a mod can be settled without opening a card and without searching the database's bytes (a byte
            // search cannot tell `Elysia_hair` from `Elysia_Hair`, which is the whole point since 2026-12-17). The
            // exact spelling wins; a stand-in of another case says so in its own line.
            // The library has to be open for the index to answer (`active_dir`), as every other subcommand does.
            let lib = lib.ok_or("library directory required: ok-extract <game> --oklib guid <library> <GUID>...")?;
            // **A GUID in the library's place answers `none` for everything.** `lib` is args[1] and the GUIDs are
            // args[2..], so `--oklib guid A B C` silently eats A, and with no library open the index answers nothing
            // at all: every remaining GUID comes back "no archive of this installation declares it". That reads
            // exactly like "the mod is not installed" and it is how this line kept concluding mods were missing when
            // they were sitting in `mods/` (2026-12-17: acchairF, Evaan.Naruto.Mod, Falcon_Acc and
            // com.nep.neptuniastuffreworks all answered `none`, then all answered `ok` once the library was passed).
            if !lib.is_dir() {
                return Err(format!(
                    "the library directory must come first: ok-extract <game> --oklib guid <library> <GUID>...\n\
                     got `{}`, which is not a directory -- if that is a GUID, every answer below would have been a\n\
                     false `none`, because the index cannot answer with no library open",
                    lib.display()));
            }
            ensure_library(&lib)?;
            for guid in &args[2..] {
                match crate::modsindex::guid_archive(&game.join("mods"), guid) {
                    Some(path) => println!("OKGUID ok\t{guid}\t{}", path.display()),
                    None => println!("OKGUID none\t{guid}\tno archive of this installation declares it"),
                }
            }
        }
        "zipmods" => {            // zipmods <dir>...: what each chosen game directory offers (the settings page's question, ok_zipmod_count).
            for dir in args[1..].iter().map(PathBuf::from) {
                match crate::mods::zipmod_count(&dir) {
                    Ok(n) => println!("OKZIPMODS ok\t{}\t{n}", dir.display()),
                    Err(e) => println!("OKZIPMODS none\t{}\t{e}", dir.display()),
                }
            }
        }
        "answers" => {
            // answers <OK card>...: the questions of the open the card answers (okLt, tree_answers.rs), one a line.
            // Which answer a card lacks is what its strict open names; this says which it has, so two cards made from
            // the same original can be compared when one of them opens and the other does not.
            for card in args[1..].iter().map(PathBuf::from) {
                let bytes = std::fs::read(&card).map_err(|e| format!("{}: {e}", card.display()))?;
                match crate::tree_answers::parse(&bytes) {
                    None => println!("OKANSWERS none\t{}\tno okLt chunk (not an OK card, or an older version)", card.display()),
                    Some(table) => {
                        let mut rows: Vec<(String, String, usize)> = table.iter()
                            .map(|((kind, key), value)| (kind.clone(), String::from_utf8_lossy(key).replace('\n', ","), value.len())).collect();
                        rows.sort();
                        for (kind, key, bytes) in &rows { println!("OKANSWER\t{}\t{kind}\t{key}\t{bytes}", card.display()); }
                        println!("OKANSWERS ok\t{}\t{} answer(s)", card.display(), rows.len());
                    }
                }
            }
        }
        "strict-check" => {
            // strict-check <lib> <OK card>... [--report]: every outfit opens from the card and the shared resources
            // only. --report also prints what `okLb` needs -- OKSTRICTDIGEST <digest> <parts> and OKSTRICTMODELS with
            // the library models these opens read -- so the caller need not open the card again to write it
            // (okclothes::file::wear_into). Only for a single card.
            let lib = lib.ok_or("library directory required")?;
            let report = args.iter().any(|a| a == "--report");
            let mut failed = 0;
            for card in args[2..].iter().filter(|a| !a.starts_with("--")).map(PathBuf::from) {
                let t = std::time::Instant::now();
                // The part count comes out of the same open either way, so this gate always asks for it (2026-12-11):
                // `OKSTRICT ok` means "every outfit opened", NOT "nothing is missing" -- it accepts the gaps it has
                // answers for. Measured that day: a card whose pack was stripped opened `ok` with 48 parts where the
                // same card with its pack has 53, i.e. five parts gone and no line said so. A gate that only answers
                // "ok" cannot answer "how many are missing", so the number travels on the ok line itself.
                // The extra cost is hashing outfit 0 (the opens happen either way); OKSTRICTDIGEST / OKSTRICTMODELS
                // stay behind --report, so nothing that parses those lines sees a new one.
                match std::fs::read(&card).map_err(|e| e.to_string()).and_then(|bytes| open_outfits_reporting(&lib, &bytes, "strict", true)) {
                    Ok((digest, models)) => {
                        if report {
                            if let Some((d, parts)) = &digest { println!("OKSTRICTDIGEST {d} {parts}"); }
                            println!("OKSTRICTMODELS {}", models.join(" "));
                        }
                        let parts = digest.as_ref().map(|(_, p)| format!("\tparts={p}")).unwrap_or_else(|| "\tparts=?".into());
                        println!("OKSTRICT ok\t{}\t{:.1}s{parts}", card.display(), t.elapsed().as_secs_f64());
                    }
                    Err(e) => {
                        failed += 1;
                        // A trimmed pack that fails here usually fails because the library is not the one it was
                        // trimmed against; without this the gap reads as an ordinary missing part.
                        let hint = std::fs::read(&card).ok().and_then(|b| trim_note(&b, &lib))
                            .map(|n| format!("\t{n}")).unwrap_or_default();
                        println!("OKSTRICT error\t{}\t{e}{hint}", card.display());
                    }
                }
            }
            if failed > 0 { return Err(format!("{failed} card(s) failed")); }
        }
        "outfit-gaps" => {
            // outfit-gaps <lib> [--zipmods DIR[;DIR]] <card>...: what each outfit names and nothing provides
            //   (outfit_gaps.rs). Prints OKGAPS <severe|minor> card outfit count parts; OKGAPS ok card when no outfit
            //   lacks anything. With --zipmods, those folders are searched for the GUIDs the tree cannot answer, and
            //   each gap says which archive there could complete it (`guid@path`) — the list `fill_gaps` works from.
            //   Without it nothing extra is scanned, so an ordinary run costs exactly what it did before.
            let lib = lib.ok_or("library directory required")?;
            let mut args = args.to_vec();
            if let Some(i) = args.iter().position(|a| a == "--zipmods") {
                let dirs = args.get(i + 1).ok_or("--zipmods needs a folder (several separated by ';')")?.clone();
                crate::mods::set_extra_zipmod_dirs(dirs.split(';').filter(|s| !s.is_empty()).map(PathBuf::from).collect());
                for missing in crate::mods::missing_extra_zipmod_dirs() {
                    // A path that is gone is not the same as a card that lacks parts: say which it is.
                    println!("OKGAPS path-missing\t{}", missing.display());
                }
                args.drain(i..=i + 1);
            }
            // A game folder instead of a library: original cards are scanned against its mods.
            let library_root = crate::oklib::ensure_library(&lib)?;
            for card in args[2..].iter().map(PathBuf::from) {
                // `scan` only looks at a library card; an original card in a library root comes back with an empty
                // list, which used to print as `ok` — "nothing is missing" and "I did not look" said the same thing
                // (2026-11-18: kks_Saria printed ok here while the reader's own open reported four missing items).
                if library_root && !crate::oklib::is_library_card(&card) {
                    println!("OKGAPS not-scanned\t{}\toriginal card: its gaps come from the open, not from this scan", card.display());
                    continue;
                }
                crate::outfit_gaps::clear_empty_slots();
                let outfits = crate::outfit_gaps::scan(&lib, &card)?;
                // Items worn as the vanilla item of the same id because their GUID is not installed (outfit_gaps.rs
                // `report_vanilla_stand_in`): they look like clothes, so they are listed on their own.
                for row in crate::outfit_gaps::empty_slots().into_iter().filter(|r| r.starts_with("part=stand-in")) {
                    println!("OKSTANDIN\t{}\t{row}", card.display());
                }
                // The denominator of every count below, printed for every card whether or not anything is lacking:
                // `scan` returns one entry an outfit it could parse (0..7, stopping at the first that will not), so
                // this is what "N outfits lack items" is N of. Without it the runner's summary was a bare count:
                // `73 outfits lack items` with no total anywhere -- and measured on the hundred crowd cards the
                // total is **707** (101 x 7), so that 73 was 10.3%, not the list of 73 problems it read like.
                // Its own liveness is that it is never 0 for a card that opened: a card with no parseable outfit
                // would say so here instead of saying nothing.
                println!("OKGAPS outfits\t{}\t{}", card.display(), outfits.len());
                let lacking: Vec<_> = outfits.iter().filter(|o| !o.gaps.is_empty()).collect();
                if lacking.is_empty() { println!("OKGAPS ok\t{}", card.display()); }
                for o in lacking {
                    let parts: Vec<String> = o.gaps.iter().map(|g| format!("{}:{}", g.part, g.id)).collect();
                    println!("OKGAPS {}\t{}\t{}\t{}\t{}", if o.severe { "severe" } else { "minor" }, card.display(), o.outfit, o.gaps.len(), parts.join(" "));
                    // One line a gap with what the card names and, when a searched folder has it, the archive that
                    // could complete it. The card records the **GUID**, never the file name, so the path is only ever
                    // what was found here — a gap with no path is left without one rather than guessed at.
                    for g in &o.gaps {
                        let wanted = std::collections::HashSet::from([g.guid.clone()]);
                        let found = (!g.guid.is_empty()).then(|| crate::mods::find_guids_in_extra(&wanted)).unwrap_or_default();
                        println!("OKGAP\t{}\t{}\t{}\t{}\t{}\t{}\t{}", card.display(), o.outfit, g.part, g.category, g.id, g.guid,
                            found.get(&g.guid).map(|p| p.display().to_string()).unwrap_or_default());
                    }
                }
            }
        }
        "crowd-check" => {
            // crowd-check <lib> <card>...: whether the hundred-girl room can use each card's outfit 0 (dressed, every drawn
            // material supported): OKCROWD lines (oklib/crowd_check.rs).
            crowd_check::cli(&lib.ok_or("library directory required")?, game, &args[2..])?;
        }
        "check" => {
            // check <lib>: every mesh record decodes with the current layout.
            let lib = lib.ok_or("library directory required")?;
            let (models, fixed, failures) = check_models(&lib)?;
            println!("OKCHECK models={models} mesh_records={fixed} failures={}", failures.len());
            for f in failures.iter().take(20) { println!("  {f}"); }
        }
        "repack" => {
            // repack <lib> [threads]: migrate legacy mesh records (texture_plan layout).
            let lib = lib.ok_or("library directory required")?;
            let threads = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(8);
            let (models, fixed, failures) = repack(&lib, threads, |q, raw| crate::unity::migrate_mesh_record(q, raw))?;
            println!("OKREPACK models={models} fixed={fixed} failures={}", failures.len());
            for f in failures.iter().take(20) { println!("  {f}"); }
        }
        "models" => {
            // models <lib>: every OK model with its record counts by query.
            let lib = lib.ok_or("library directory required")?;
            let models = model_summary(&lib);
            let mut queries: BTreeMap<String, usize> = BTreeMap::new();
            let bytes: u64 = models.iter().map(|m| m.2).sum();
            for m in &models { for (q, n) in &m.3 { *queries.entry(q.clone()).or_default() += n; } }
            println!("OKLIB MODELS count={} bytes={} records={}", models.len(), bytes, models.iter().map(|m| m.1).sum::<usize>());
            for (q, n) in queries { println!("  {q:32} {n}"); }
        }
        "vanilla-entry" => {
            // vanilla-entry <lib> <cat>:<id>…: what the ORIGINAL game's own list says about those slots, through the
            // loader an open uses (`load_characustom_dir_shared`). Asked because `ChaControl.cs:10526` falls back to
            // the category's `defaultId` when an id is not in the list, and whether that changes anything depends on
            // what the default row IS: `p_dummy` means the game wears nothing either (2026-12-17).
            let lib = lib.ok_or("library directory required")?;
            ensure_library(&lib)?;
            let root = crate::oklib::root_for_card(game, None);
            let catalog = crate::list::load_characustom_dir_shared(&root.join("abdata/list/characustom"));
            for spec in &args[2..] {
                let Some((c, i)) = spec.split_once(':') else {
                    println!("OKVANILLA bad-spec\t{spec}\t(want cat:id)"); continue;
                };
                let (Ok(cat), Ok(id)) = (c.trim().parse::<i32>(), i.trim().parse::<i32>()) else {
                    println!("OKVANILLA bad-spec\t{spec}\t(want cat:id)"); continue;
                };
                match catalog.get(cat, id) {
                    Some(e) => println!("OKVANILLA ok\t{cat}\t{id}\tname={}\tMainAB={}\tMainData={}\tparent={}",
                        e.name, e.main_ab, e.main_data, e.parent),
                    None => println!("OKVANILLA none\t{cat}\t{id}\tthe original list has no such id"),
                }
            }
        }
        "mod-declares" => {
            // mod-declares <mods dir> <cat>:<id>…: whether any INSTALLED zipmod's own list declares that slot, and
            // which archive. `CompatibilityResolve` (UniversalAutoResolver.cs:1231) is what an item with no ext record
            // falls back on, and its second step is "any installed mod with that category and original id" -- so
            // whether that step can save a given card is exactly this question. A tool-only scan: it walks the tree,
            // which an **open** must never do (AGENTS.md).
            let mods = PathBuf::from(args.get(1).ok_or("mods directory required")?);
            if !mods.is_dir() { return Err(format!("{} is not a directory", mods.display())); }
            let catalog = crate::list::load_mods_catalog(&mods);
            for spec in &args[2..] {
                let parsed = spec.split_once(':')
                    .and_then(|(c, i)| Some((c.trim().parse::<i32>().ok()?, i.trim().parse::<i32>().ok()?)));
                let Some((cat, id)) = parsed else { println!("OKDECLARES bad-spec\t{spec}\t(want cat:id)"); continue };
                match catalog.get(cat, id) {
                    Some(e) => println!("OKDECLARES ok\t{cat}\t{id}\tname={}\tMainAB={}\tMainData={}\tzip={}",
                        e.name, e.main_ab, e.main_data, e.extra.get("__zip").map(String::as_str).unwrap_or("-")),
                    None => println!("OKDECLARES none\t{cat}\t{id}\tno installed zipmod declares this slot"),
                }
            }
        }
        "head-of" => {
            // head-of <library> <card|@list>…: which head each card wears -- the vanilla one, or a mod's, and then
            // which archive, bundle and prefab. The head path adopts a mod head only when the prefab holds a
            // **mesh** called `cf_O_face`, while the original looks for a **GameObject** of that name
            // (`ChaReference.cs:231-241`), so a head mod that renames its mesh is worn by the game and not by us.
            // This counts how many heads and how many cards that is, before anything is changed for them.
            // Tool only: it loads the whole mods catalogue, which an open may never do.
            let lib = lib.ok_or("library directory required")?;
            let _ = &lib;
            let vanilla = crate::list::load_characustom_dir_shared(&game.join("abdata/list/characustom"));
            let mods = crate::list::load_mods_catalog(&game.join("mods"));
            let mut wanted: Vec<String> = Vec::new();
            for arg in &args[2..] {
                match arg.strip_prefix('@') {
                    Some(list) => wanted.extend(std::fs::read_to_string(list).map_err(|e| format!("{list}: {e}"))?
                        .lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned)),
                    None => wanted.push(arg.clone()),
                }
            }
            let (mut cards, mut vanilla_heads, mut mod_heads, mut unknown) = (0, 0, 0, 0);
            for path in &wanted {
                let Ok(card) = crate::card::parse_card_outfit(std::path::Path::new(path), 0) else { continue };
                cards += 1;
                let id = card.head_id;
                if vanilla.get(100, id).is_some() { vanilla_heads += 1; continue; }
                match mods.get(100, id) {
                    Some(e) => {
                        mod_heads += 1;
                        println!("OKHEAD mod\t{id}\t{}\t{}\t{}\t{}\t{path}", e.name, e.main_ab, e.main_data,
                            e.extra.get("__zip").map(String::as_str).unwrap_or("-"));
                    }
                    None => { unknown += 1; println!("OKHEAD absent\t{id}\t{path}"); }
                }
            }
            println!("OKHEAD total\tcards={cards}\tvanilla={vanilla_heads}\tmod={mod_heads}\tnot installed={unknown}");
        }
        "bare-ids" => {
            // bare-ids <library> <card>…: for each card, the face slots it stores as a bare id -- no GUID beside it
            // and no row in the vanilla lists -- and whether any installed mod declares that category and id, which
            // is exactly what `CompatibilityResolve`'s second step can answer (`mods::apply_compatibility_resolve`).
            // Parses the card and asks the index; it does not open the character, so a whole collection can be
            // counted in the time one open takes.
            let lib = lib.ok_or("library directory required")?;
            // The installation's own lists and its own mods, read directly: this counts what a card stores against
            // what the machine has, and it is not an open, so it neither activates the library's replay nor goes
            // through a card's view. `lib` is here because the index lives beside it.
            let _ = &lib;
            let vanilla = crate::list::load_characustom_dir_shared(&game.join("abdata/list/characustom"));
            let mods = game.join("mods");
            let (mut cards, mut with_bare, mut answerable, mut slots, mut answered) = (0, 0, 0, 0, 0);
            // `@<file>` is a list of cards, one per line: a whole collection's paths do not fit on a Windows command
            // line (9,587 of them with CJK folder names ran into "The command line is too long" in batches of 120).
            let mut wanted: Vec<String> = Vec::new();
            for arg in &args[2..] {
                match arg.strip_prefix('@') {
                    Some(list) => wanted.extend(std::fs::read_to_string(list)
                        .map_err(|e| format!("{list}: {e}"))?
                        .lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned)),
                    None => wanted.push(arg.clone()),
                }
            }
            for path in &wanted {
                let path = PathBuf::from(path);
                let Ok(card) = crate::card::parse_card_outfit(&path, 0) else {
                    println!("OKBARE unreadable\t{}", path.display());
                    continue;
                };
                cards += 1;
                let (mut bare, mut ok) = (0, 0);
                for (category, id, _) in card.bare_texture_slots() {
                    if vanilla.get(category, id).is_some() { continue; }
                    if card.resolves.iter().any(|r| r.category_no == category && r.names_card_id(id)) { continue; }
                    bare += 1;
                    let hit = crate::modsindex::list_slot_archive_in(&lib, &mods, category, id);
                    if hit.is_some() { ok += 1; }
                    println!("OKBARE slot\t{}\t{category}\t{id}\t{}", path.display(),
                        hit.map(|(g, _)| g).unwrap_or_else(|| "-".into()));
                }
                slots += bare; answered += ok;
                if bare > 0 { with_bare += 1; }
                if ok > 0 { answerable += 1; }
            }
            println!("OKBARE total\tcards={cards}\twith bare ids={with_bare}\tany answered={answerable}\t\
                slots={slots}\tslots answered={answered}");
        }
        "bare-ids-all" => {
            // bare-ids-all <library> <card|@list>…: `bare-ids` over EVERY category a card names by id (hair,
            //   clothes, sub parts, accessories, body, face), not only the face textures the resolve step answers
            //   today. Per slot: whether a vanilla row holds that id, whether the card carries a GUID for it, and
            //   how many installed mods declare that category and id -- none, exactly one, or several. The point of
            //   the count is that "we could answer it" and "we could answer it without guessing" are different
            //   claims: a slot several mods declare cannot be filled by id alone (2026-12-17, before extending the
            //   bare-id fallback beyond the six face categories).
            let lib = lib.ok_or("library directory required")?;
            // `--kk1 <library>`: that library's own vanilla lists, so an id **KKS does not have and Koikatsu 1
            // does** can be told apart from a bare mod id. Those are not bare at all -- the KK1 library answers
            // them -- and letting a same-numbered KKS mod take them would dress a KK1 card in another item. The
            // library has no `abdata/list/characustom` directory of its own: its answers are recorded, so the
            // catalogue is read with the library ACTIVE and the per-card loop then runs with it out of the way.
            let kk1 = args.iter().position(|a| a == "--kk1").and_then(|i| args.get(i + 1)).map(PathBuf::from);
            let kk1_vanilla = match &kk1 {
                Some(kk1_lib) => {
                    let activated = ensure_library(kk1_lib)?;
                    let catalog = crate::list::load_characustom_dir(&kk1_lib.join("abdata/list/characustom"));
                    // **An empty catalogue must not read as "nothing matched".** If the library answers no list at
                    // all, every id looks like a bare mod id and the KK1 column is silently 0 -- the same shape of
                    // false green as a comparison where both sides parsed nothing (2026-12-17, twice already).
                    println!("OKBAREALL kk1-library\tactivated={activated}\trows={}", catalog.by_id.len());
                    if catalog.by_id.is_empty() {
                        return Err(format!("{} answered no vanilla list: its recorded answers do not cover \
                            abdata/list/characustom, so \"no KK1 item among the bare ids\" cannot be concluded",
                            kk1_lib.display()));
                    }
                    Some(catalog)
                }
                None => None,
            };
            let slots = crate::modsindex::list_slot_map(&lib);
            let mut wanted: Vec<String> = Vec::new();
            for arg in &args[2..] {
                if arg == "--kk1" { continue; }
                if kk1.as_ref().is_some_and(|k| k.as_os_str() == std::ffi::OsStr::new(arg)) { continue; }
                match arg.strip_prefix('@') {
                    Some(list) => wanted.extend(std::fs::read_to_string(list).map_err(|e| format!("{list}: {e}"))?
                        .lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned)),
                    None => wanted.push(arg.clone()),
                }
            }
            let run = || -> Result<(), String> {
            let vanilla = crate::list::load_characustom_dir_shared(&game.join("abdata/list/characustom"));
            // group -> [slots, bare, unique, several, none, cards with a bare slot, bare in the mod id range,
            //           bare in the vanilla id range]. **The last two are not the same finding.** An id below
            //           100000 that no vanilla row holds is a gap in the lists we loaded, not a mod id a card
            //           names without its GUID; counting them together would overstate what a bare-id fallback
            //           could fix (2026-12-17: the first run of this counted a sub-parts id of 7 as a bare id).
            let mut per_group: std::collections::BTreeMap<&'static str, [i64; 8]> = Default::default();
            let (mut cards, mut unreadable, mut kk1_answered) = (0i64, 0i64, 0i64);
            for path in &wanted {
                let path = PathBuf::from(path);
                let Ok(card) = crate::card::parse_card_outfit(&path, 0) else { unreadable += 1; continue };
                cards += 1;
                let mut groups_hit: std::collections::BTreeSet<&'static str> = Default::default();
                for (group, category, id, property) in card.id_slots_all() {
                    let row = per_group.entry(group).or_insert([0; 8]);
                    row[0] += 1;
                    if vanilla.get(category, id).is_some() { continue; }
                    if card.resolves.iter().any(|r| r.category_no == category && r.names_card_id(id)) { continue; }
                    // Koikatsu 1's own vanilla row answers it: not a bare mod id, and not ours to redirect.
                    if kk1_vanilla.as_ref().is_some_and(|k| k.get(category, id).is_some()) {
                        println!("OKBAREALL kk1\t{group}\t{category}\t{id}\t{property}\t{}", path.display());
                        per_group.entry(group).or_insert([0; 8])[3] += 0; // counted below, not as a bare slot
                        kk1_answered += 1;
                        continue;
                    }
                    row[1] += 1;
                    if id >= 100_000 { row[6] += 1; } else { row[7] += 1; }
                    groups_hit.insert(group);
                    let declarers = slots.get(&(category, id)).map(Vec::as_slice).unwrap_or(&[]);
                    match declarers.len() {
                        0 => row[4] += 1,
                        1 => row[2] += 1,
                        _ => row[3] += 1,
                    }
                    println!("OKBAREALL slot\t{group}\t{category}\t{id}\t{}\t{}\t{property}\t{}",
                        declarers.len(), declarers.join(","), path.display());
                }
                for group in groups_hit { per_group.entry(group).or_insert([0; 8])[5] += 1; }
            }
            for (group, row) in &per_group {
                println!("OKBAREALL group\t{group}\tslots={}\tbare={}\tmod_id={}\tvanilla_id={}\tunique={}\t\
                    several={}\tnone={}\tcards={}", row[0], row[1], row[6], row[7], row[2], row[3], row[4], row[5]);
            }
            // **How many rows the vanilla catalogue even has per category.** A slot counted as "bare" because no
            // vanilla row holds its id says nothing until this is known: a category with 0 rows means the lists we
            // loaded do not cover it, and then every id of that category looks bare (2026-12-17, the sub-parts
            // categories came out as 3,974 "bare" vanilla-range ids, which is most of every card's sub parts).
            for category in [100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 121, 122, 123, 124,
                125, 126, 127, 128, 129, 130, 200, 201, 202, 210, 211, 212, 400, 401, 402, 403, 404, 405, 406, 407,
                408, 410, 411, 412, 413, 414, 415, 420, 423, 424, 433] {
                let rows = vanilla.by_id.keys().filter(|(c, _)| *c == category).count();
                println!("OKBAREALL vanilla\t{category}\trows={rows}");
            }
            println!("OKBAREALL total\tcards={cards}\tunreadable={unreadable}\tkk1_answered={kk1_answered}");
            Ok(())
            };
            match &kk1 { Some(kk1_lib) => without_library(kk1_lib, run)?, None => run()? }
        }
        "list-slot-stats" => {
            // list-slot-stats <library>: how much the load-order comparison actually decides. `CompatibilityResolve`
            // takes the FIRST declaring mod in load order (`Sideloader.cs:648` orders by manifest GUID), so the
            // comparison only matters where several installed mods declare the same category and id -- and it only
            // matters in a way anyone can see where ordinal order and the invariant collation disagree about the
            // winner. Both numbers, rather than a claim that the comparison "is right".
            let lib = lib.ok_or("library directory required")?;
            let groups = crate::modsindex::list_slot_contested(&lib);
            let mut differ = Vec::new();
            for (cat, slot, guids) in &groups {
                let pick = |cmp: &dyn Fn(&str, &str) -> std::cmp::Ordering| {
                    let mut best = guids[0].clone();
                    for g in &guids[1..] { if cmp(g, &best) == std::cmp::Ordering::Less { best = g.clone(); } }
                    best
                };
                let ours = pick(&|a: &str, b: &str| crate::modsindex::guid_order_pub(a, b));
                let ordinal = pick(&|a: &str, b: &str| a.cmp(b));
                if ours != ordinal { differ.push((*cat, *slot, ours, ordinal)); }
            }
            // `CompatibilityResolve` only ever asks about a character category, so the character-only pair is the
            // one that bounds what a card can feel; the whole-table pair is there so the two are not confused
            // (studio and other lists share the table and dominate it).
            let chara = |c: i32| (100..=440).contains(&c);
            println!("OKSLOTSTAT\tcontested groups\t{}\tchara 100-440\t{}",
                groups.len(), groups.iter().filter(|(c, _, _)| chara(*c)).count());
            println!("OKSLOTSTAT\tordinal would pick another\t{}\tchara 100-440\t{}",
                differ.len(), differ.iter().filter(|(c, _, _, _)| chara(*c)).count());
            for (cat, slot, ours, ordinal) in differ.iter().take(20) {
                println!("OKSLOTSTAT\tdiffers\t{cat}\t{slot}\tcollation={ours}\tordinal={ordinal}");
            }
        }
        "prefab-dir" => {
            // prefab-dir <zipmod|-> <ab> [main_data]: what the **prefab directory** of that bundle holds, and what
            // `proves_no_meshes` concludes from it. That answer is a gate on an open: a replaying library model whose
            // directory "proves" a prefab has no meshes never opens the bundle at all
            // (`unity.rs` `meshes_for_maindata_with_clothes_kind`), so a directory that saw nothing costs the whole
            // part -- for a head, the face texture with it, and a face with no texture is drawn black (2026-12-17,
            // `Haruno Chika` and `小柴郡`). **An empty directory and a directory that lists other things are two
            // different answers**, and nothing printed them apart. Tool only: it parses the archive, which an open
            // with a library does not do.
            // `@<file>`: one `zip<TAB>bundle<TAB>main_data` a line, because a path with CJK folders does not
            // survive a Windows command line built by another process (`io.popen` hands cmd mojibake and it
            // answers "The system cannot find the path specified" -- 124 of 124 heads failed that way,
            // 2026-12-17). Every row prints its own `OKPREFABDIR row` line first so the answers can be matched up.
            if args.get(1).is_some_and(|arg| arg == "session-draws") {
                use std::hash::{DefaultHasher, Hash, Hasher};
                let card = Path::new(args.get(2).ok_or("session-draws requires a card")?);
                let outfit = args
                    .get(3)
                    .map(|value| value.parse::<i32>().map_err(|error| error.to_string()))
                    .transpose()?
                    .unwrap_or(0);
                let session = crate::session::open(game, Some(card), outfit)?;
                for part in &session.parts {
                    let mut index_hasher = DefaultHasher::new();
                    part.indices.hash(&mut index_hasher);
                    let material = part.source_material.as_ref();
                    println!("{}", serde_json::json!({
                        "role": part.role,
                        "name": part.name,
                        "property": part.source_property,
                        "renderers": part.source_renderer_names,
                        "visible": part.render_visible,
                        "draw_layer": part.draw_layer,
                        "material": material.map(|value| &value.name),
                        "queue": material.map(|value| value.render_queue),
                        "vertices": part.positions.len(),
                        "indices": part.indices.len(),
                        "index_hash": format!("{:016x}", index_hasher.finish()),
                    }));
                }
                return Ok(());
            }
            if args.get(1).is_some_and(|arg|arg=="renderer-slots") {
                // The input lists either standalone bundle paths or zipmod<TAB>bundle pairs.
                let list=args.get(2).ok_or("renderer-slots requires a bundle list")?;
                let input=std::fs::read_to_string(list).map_err(|e|format!("{list}: {e}"))?;
                for row in input.lines().map(str::trim).filter(|row|!row.is_empty()) {
                    let parsed=if let Some((zip,bundle))=row.split_once('\t') {
                        crate::unity::parse_bundle_zip_cached(Path::new(zip),bundle)
                    } else { crate::unity::parse_bundle_path_cached(Path::new(row)) };
                    let records=parsed.as_ref().map(|bundle|bundle.renderer_slot_audit());
                    println!("{}",serde_json::json!({"source":row,"renderers":records}));
                }
                return Ok(());
            }
            if let Some(list) = args.get(1).and_then(|a| a.strip_prefix('@')) {
                let text = std::fs::read_to_string(list).map_err(|e| format!("{list}: {e}"))?;
                let names: Vec<&String> = args[2..].iter().collect();
                for row in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
                    let mut it = row.split('\t');
                    let (Some(zip), Some(ab), Some(main)) = (it.next(), it.next(), it.next()) else {
                        println!("OKPREFABDIR badrow\t{row}"); continue;
                    };
                    println!("OKPREFABDIR row\t{zip}\t{ab}\t{main}");
                    let Some(parsed) = crate::unity::parse_bundle_zip_cached(std::path::Path::new(zip), ab) else {
                        println!("OKPREFABDIR no-bundle\t{zip}\t{ab}"); continue;
                    };
                    let dir = parsed.prefab_directory();
                    println!("OKPREFABDIR\troots={}\tobjects={}\tmeshes={}", dir.roots.len(),
                        dir.objects.iter().map(std::collections::BTreeSet::len).sum::<usize>(), dir.meshes.len());
                    println!("OKPREFABDIR\tproves_no_meshes({main})\t{}", dir.proves_no_meshes(main));
                    for name in &names {
                        let key = name.to_ascii_lowercase();
                        println!("OKPREFABDIR\tname\t{name}\tgameobject={}\tmesh={}",
                            dir.contains(name) || dir.objects.iter().any(|o| o.contains(&key)),
                            dir.meshes.contains(&key));
                    }
                }
                return Ok(());
            }
            // `meshes` as a name queries each mesh the head path would take: its mesh asset's name, the GameObject
            // names of the renderers drawing it, its material and its submesh. Normalising a head mod's part names
            // to the original's vocabulary turns on whether a mesh drawn by several renderers arrives as one entry
            // carrying several names or as one entry a renderer, and nothing printed that (2026-12-17).
            if args.get(4).is_some_and(|n| n == "meshes") {
                let zip = PathBuf::from(args.get(1).ok_or("zipmod required")?);
                let ab = args.get(2).ok_or("bundle path required")?;
                let main = args.get(3).ok_or("main_data required")?;
                let parsed = crate::unity::parse_bundle_zip_cached(&zip, ab).ok_or("bundle not readable")?;
                let (meshes, _) = parsed.meshes_for_maindata(main);
                // And which renderers the head path leaves behind: a head mod can carry the card's hair and parts
                // of its outfit inside the head prefab (`[NewBie]Asagi_Igawa_Head`: `backhair`, `dogears`,
                // `asagi_mesh.033`), so "taken" and "in the prefab" being different numbers is the whole question.
                let (all, _) = parsed.meshes_for_maindata_including_disabled(main);
                let taken: std::collections::BTreeSet<(i64, usize)> =
                    meshes.iter().map(|m| (m.path_id, m.submesh_index)).collect();
                for m in &all {
                    if !taken.contains(&(m.path_id, m.submesh_index)) {
                        println!("OKHEADMESH left-out\t{}\tsub={}\trenderers={}\tmaterial={}\tverts={}",
                            m.name, m.submesh_index, m.renderer_names.join(","),
                            m.mat.as_ref().map(|x| x.name.as_str()).unwrap_or("-"), m.positions.len());
                    }
                }
                // And the bundle's whole mesh set beside the prefab's, so "the prefab has 18 meshes and we took
                // 14" can be answered name by name instead of by subtraction: a mesh of the bundle that no
                // GameObject under this prefab draws is not a part we dropped.
                let dir = parsed.prefab_directory();
                let under: std::collections::BTreeSet<String> =
                    all.iter().map(|m| m.name.to_ascii_lowercase()).collect();
                for name in &dir.meshes {
                    if !under.contains(name) {
                        println!("OKHEADMESH not-in-prefab\t{name}");
                    }
                }
                // Every renderer's own switch and its ancestors', which is a different question from "did we keep
                // the mesh": the prefab can ship a renderer switched off.
                for line in parsed.renderer_activity_lines() {
                    println!("OKHEADMESH activity\t{line}");
                }
                let uniq = |v: &[crate::unity::ExtractedMesh]| v.iter().map(|m| m.name.to_ascii_lowercase()).collect::<std::collections::BTreeSet<_>>().len();
                println!("OKHEADMESH\tdrawn={}\tdrawn_names={}\tin_prefab={}\tprefab_names={}\tbundle_names={}",
                    meshes.len(), uniq(&meshes), all.len(), uniq(&all), dir.meshes.len());
                for m in &meshes {
                    // Where the mesh sits, in the prefab's own space: two meshes of one garment can only be told
                    // apart by name otherwise, and a name is what we are trying not to argue from (2026-12-17).
                    let bounds = |axis: usize| {
                        let vals: Vec<f32> = m.positions.iter().map(|p| p[axis]).collect();
                        let lo = vals.iter().copied().fold(f32::INFINITY, f32::min);
                        let hi = vals.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                        format!("{lo:.3}..{hi:.3}")
                    };
                    println!("OKHEADMESH bounds\t{}\tsub={}\tx={}\ty={}\tz={}", m.name, m.submesh_index,
                        bounds(0), bounds(1), bounds(2));
                    println!("OKHEADMESH\t{}\tsub={}\tpath_id={}\trenderers={}\tmaterial={}\tshader={}\tverts={}",
                        m.name, m.submesh_index, m.path_id, m.renderer_names.join(","),
                        m.mat.as_ref().map(|x| x.name.as_str()).unwrap_or("-"),
                        m.mat.as_ref().map(|x| x.shader.as_str()).unwrap_or("-"),
                        m.positions.len());
                }
                return Ok(());
            }
            let zip = PathBuf::from(args.get(1).ok_or("zipmod required")?);
            let ab = args.get(2).ok_or("bundle path required (e.g. chara/x.unity3d)")?;
            let Some(parsed) = crate::unity::parse_bundle_zip_cached(&zip, ab) else {
                println!("OKPREFABDIR no-bundle\t{}\t{ab}", zip.display());
                return Ok(());
            };
            let dir = parsed.prefab_directory();
            println!("OKPREFABDIR\troots={}\tobjects={}\tmeshes={}", dir.roots.len(),
                dir.objects.iter().map(std::collections::BTreeSet::len).sum::<usize>(), dir.meshes.len());
            for (i, o) in dir.objects.iter().enumerate().take(4) {
                let mut names: Vec<&str> = o.iter().take(8).map(String::as_str).collect();
                if o.len() > names.len() { names.push("…"); }
                println!("OKPREFABDIR\tfile{i}\t{}", names.join(","));
            }
            let mut meshes: Vec<&str> = dir.meshes.iter().take(10).map(String::as_str).collect();
            if dir.meshes.len() > meshes.len() { meshes.push("…"); }
            println!("OKPREFABDIR\tmeshes\t{}", meshes.join(","));
            if let Some(main) = args.get(3) {
                println!("OKPREFABDIR\tproves_no_meshes({main})\t{}", dir.proves_no_meshes(main));
            }
            // **GameObject or mesh?** The original finds a head's face, eyes and eyebrows by **GameObject** name
            // (`ChaReference.cs:231-241`, `findAssist.GetObjectFromName`), while our head path decides whether to
            // adopt a head mod by a **mesh** name (`pick_named(&ms, "cf_O_face")`). A mod head whose GameObject is
            // `cf_O_face` and whose mesh is something else is a different bug from one that renames both, and
            // nothing printed the two apart (2026-12-17, `[NewBie]Asagi_Igawa_Head`).
            for name in args.iter().skip(4) {
                let key = name.to_ascii_lowercase();
                println!("OKPREFABDIR\tname\t{name}\tgameobject={}\tmesh={}",
                    dir.contains(name) || dir.objects.iter().any(|o| o.contains(&key)),
                    dir.meshes.contains(&key));
            }
        }
        "migrations" => {
            // migrations <mods dir> [--dump]: every `<migrationInfo><info …>` in every zipmod under that folder,
            // counted by `migrationType`. **We only apply StripAll** (`mods.rs` `strip_all_manifest_for_game`), while
            // Sideloader has three types (`MigrationType`: Migrate, MigrateAll, StripAll) and applies all of them, so
            // an id a mod migrates reads here as "not installed" or "not in the list" while the game resolves it
            // (2026-12-17, asked because 802+219 items came back as absent). --dump prints each entry.
            let dir = PathBuf::from(args.get(1).ok_or("mods directory required")?);
            if !dir.is_dir() { return Err(format!("{} is not a directory", dir.display())); }
            let dump = args.iter().any(|a| a == "--dump");
            let mut zips: Vec<PathBuf> = Vec::new();
            let mut stack = vec![dir.clone()];
            while let Some(d) = stack.pop() {
                let Ok(entries) = std::fs::read_dir(&d) else { continue };
                for e in entries.flatten() {
                    let p = e.path();
                    if p.is_dir() { stack.push(p); }
                    else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("zipmod")) { zips.push(p); }
                }
            }
            zips.sort();
            println!("OKMIG archives={}", zips.len());
            use std::sync::atomic::{AtomicUsize, Ordering};
            let with_any = AtomicUsize::new(0);
            let rows: Vec<String> = {
                use rayon::prelude::*;
                zips.par_iter().flat_map_iter(|zip| {
                    let mut out: Vec<String> = Vec::new();
                    let Some(bytes) = crate::mods::zipmod_file_suffix(zip, "manifest.xml") else { return out.into_iter() };
                    let text = String::from_utf8_lossy(&bytes).to_string();
                    let Ok(doc) = roxmltree::Document::parse(&text) else { return out.into_iter() };
                    let mut any = false;
                    for info in doc.root_element().children()
                        .filter(|n| n.has_tag_name("migrationInfo")).flat_map(|n| n.children())
                        .filter(|n| n.has_tag_name("info"))
                    {
                        any = true;
                        out.push(format!("{}\t{}\t{}\t{}\t{}\t{}\t{}",
                            info.attribute("migrationType").unwrap_or("Migrate"),
                            info.attribute("category").unwrap_or(""),
                            info.attribute("guidOld").unwrap_or("").trim(),
                            info.attribute("guidNew").unwrap_or("").trim(),
                            info.attribute("idOld").unwrap_or(""),
                            info.attribute("idNew").unwrap_or(""),
                            zip.display()));
                    }
                    if any { with_any.fetch_add(1, Ordering::Relaxed); }
                    out.into_iter()
                }).collect()
            };
            let mut by_type: BTreeMap<&str, usize> = BTreeMap::new();
            for r in &rows { by_type.entry(r.split('\t').next().unwrap_or("?")).and_modify(|n| *n += 1).or_insert(1); }
            println!("OKMIG archives_with_migrationinfo={} entries={}", with_any.load(Ordering::Relaxed), rows.len());
            for (t, n) in &by_type {
                // All three kinds are applied since 2026-12-17 (`mods::apply_guid_migrations`); `Migrate` and
            // `MigrateAll` only when the new GUID is installed, as the original requires.
            println!("OKMIG type\t{t}\t{n}\t{}", match *t {
                "StripAll" => "applied: the resolve is dropped",
                "Migrate" => "applied when its guidNew is installed: GUID and id both move",
                "MigrateAll" => "applied when its guidNew is installed: the GUID moves",
                _ => "unknown kind -- not applied",
            });
            }
            if dump { for r in &rows { println!("OKMIGROW\t{r}"); } }
        }
        "zip-entry" => {
            // zip-entry <zipmod> <cat>:<id>…: ask **the very path an open asks** (`list::zipmod_catalog` plus
            // `get_slot`) what that archive says about those slots. `--oklib mod-list` reads the csv text, which is
            // a different question: a row can be in the file and still not come back here (2026-12-17, a `Migrate`
            // that landed on id 792 of `[nashi]Skirt v4.1`, whose csv holds that row).
            let zip = PathBuf::from(args.get(1).ok_or("zipmod required")?);
            if !zip.is_file() { return Err(format!("{} is not a file", zip.display())); }
            let cat = crate::list::zipmod_catalog(&zip);
            println!("OKZIPENTRY archive\t{}\tentries={}", zip.display(), cat.entries().count());
            for spec in args.iter().skip(2) {
                let Some((c, i)) = spec.split_once(':') else {
                    println!("OKZIPENTRY bad-spec\t{spec}\t(want cat:id)"); continue };
                let (Ok(c), Ok(i)) = (c.trim().parse::<i32>(), i.trim().parse::<i32>()) else {
                    println!("OKZIPENTRY bad-spec\t{spec}\t(want cat:id)"); continue };
                match cat.get_slot(c, i, 0) {
                    Some(e) => println!("OKZIPENTRY ok\t{c}\t{i}\tname={}\tMainAB={}\tMainData={}",
                        e.name, e.main_ab, e.main_data),
                    None => println!("OKZIPENTRY none\t{c}\t{i}\tthis archive's catalogue has no such slot"),
                }
            }
            // Everything the catalogue does hold, so "none" above can be read against it.
            let mut rows: Vec<String> = cat.entries()
                .map(|e| format!("{}\t{}\t{}", e.category_no, e.id, e.name)).collect();
            rows.sort();
            for r in rows.iter().take(40) { println!("OKZIPROW\t{r}"); }
            if rows.len() > 40 { println!("OKZIPROW\t… {} more", rows.len() - 40); }
        }
        "index-stats" => {
            // index-stats <library>: how many rows each table of `mods_index.db` holds, so a rebuild can be checked
            // against the tree it was built from instead of being taken on trust. `migration_detail` is listed
            // separately because an index written before 2026-12-17 does not have that table at all (no schema
            // bump), and "0 rows" and "no such table" are different answers.
            let lib = PathBuf::from(args.get(1).ok_or("library directory required")?);
            if !lib.is_dir() { return Err(format!("{} is not a directory", lib.display())); }
            for (table, label) in [("archive", "archives"), ("guid", "guid rows"), ("override", "override rows"),
                ("migration", "migration rows"), ("migration_detail", "migration_detail rows"),
                ("uncensor", "uncensor rows"), ("list_slot", "list_slot rows")] {
                match crate::modsindex::table_rows(&lib, table) {
                    Some(n) => println!("OKIDXSTAT\t{label}\t{n}"),
                    None => println!("OKIDXSTAT\t{label}\tno such table"),
                }
            }
            for key in ["schema", "mods_dir", "tool"] {
                match crate::modsindex::meta_value(&lib, key) {
                    Some(v) => println!("OKIDXMETA\t{key}\t{v}"),
                    None => println!("OKIDXMETA\t{key}\t-"),
                }
            }
        }
        "asset-check" => {
            // asset-check <zipmod> <MainAB> <MainData>: is that bundle inside the archive, is that prefab inside the
            // bundle, and how many meshes come out of it. **This is the layer the reader kept getting wrong**: an item
            // the card names, whose mod is installed and whose list has the id, was reported as "its archive holds no
            // mesh for it" without anyone ever asking the archive (2026-12-17). Four answers, each a different fix:
            //   no-archive / no-bundle / no-prefab / meshes=N  (N=0 with the prefab present is OUR bug, not the mod's)
            let zip = PathBuf::from(args.get(1).ok_or("zipmod path required")?);
            let main_ab = args.get(2).ok_or("MainAB required (e.g. chara/yeeted/kea.unity3d)")?;
            let main_data = args.get(3).ok_or("MainData required (the prefab name)")?;
            if !zip.is_file() {
                println!("OKASSET no-archive\t{}\t{main_ab}\t{main_data}", zip.display());
            } else if let Some(bundle) = crate::unity::parse_bundle_zip_cached(&zip, main_ab) {
                if !bundle.contains_prefab_unity(main_data) {
                    println!("OKASSET no-prefab\t{}\t{main_ab}\t{main_data}", zip.display());
                } else {
                    let (meshes, _) = bundle.meshes_for_maindata(main_data);
                    let names: Vec<&str> = meshes.iter().map(|m| m.name.as_str()).take(12).collect();
                    println!("OKASSET meshes={}\t{}\t{main_ab}\t{main_data}\t{}",
                        meshes.len(), zip.display(), names.join(","));
                }
            } else {
                println!("OKASSET no-bundle\t{}\t{main_ab}\t{main_data}", zip.display());
            }
        }
        "bundle-archive" => {
            // bundle-archive <mods dir> <abdata/...unity3d>…: which installed archives carry that bundle, from the
            // index alone (a point query, no tree walk). **This is the question "is the asset installed at all",
            // and it decides what a list row that names a missing bundle means**: the original keeps such a row
            // (`Lists.cs` LoadListInternal gates only on `ListInfoBase.Set` -- which always returns true -- and on
            // the id being free; `ListInfoBase.Set` never looks at MainAB) and then draws nothing when the load
            // fails (`ChaControl.LoadCharaFbxDataNoAsync` -> `actObj(null)`). So "row present, bundle absent" is
            // not our bug, and "row present, bundle present, nothing drawn" is.
            //
            // `asset-check` is the other half (what is inside ONE archive) and it takes a zipmod path; giving it a
            // library directory makes it print `no-archive` for everything, the vanilla body bundle included
            // (2026-12-17, and it invalidated a whole classification table before a reverse test caught it).
            let lib = PathBuf::from(args.get(1).ok_or("library directory required (it holds mods_index.db)")?);
            let mods = PathBuf::from(args.get(2).ok_or("mods directory required")?);
            for bundle in &args[3..] {
                let found = crate::modsindex::bundle_archives_in(&lib, &mods, bundle);
                if found.is_empty() {
                    println!("OKBUNDLE none\t{bundle}\tno installed archive carries it");
                } else {
                    for path in &found { println!("OKBUNDLE has\t{bundle}\t{}", path.display()); }
                }
            }
        }
        "mod-list" => {
            // mod-list <zipmod> [needle]: the list files inside a zipmod, and the rows of the csv ones (only rows
            // containing <needle> when given). **"The id is / is not in the mod's own list" has to be read, not
            // inferred**: an open that cannot draw an item says so in several different ways, and none of them
            // proves what the archive declares (協調者 2026-12-17: 看 csv 不看推論).
            let zip = PathBuf::from(args.get(1).ok_or("zipmod path required")?);
            if !zip.is_file() { return Err(format!("{} is not a file", zip.display())); }
            let needle = args.get(2).cloned().unwrap_or_default();
            let files = crate::mods::zipmod_list_files(&zip);
            println!("OKMODLIST {} list file(s) in {}", files.len(), zip.display());
            for (name, bytes) in &files {
                if name.to_ascii_lowercase().ends_with(".csv") {
                    let text = String::from_utf8_lossy(bytes);
                    let rows: Vec<&str> = text.lines()
                        .filter(|l| needle.is_empty() || l.contains(&needle)).collect();
                    println!("  {name}  ({} bytes, {} row(s){})", bytes.len(), rows.len(),
                        if needle.is_empty() { String::new() } else { format!(" matching {needle}") });
                    // No small cap: a 40-row cap silently hides the row you are looking for in any modpack list,
                    // and "not printed" then reads as "not in the list" -- the exact mistake this is here to stop.
                    for row in rows.iter().take(5000) { println!("      {}", row.trim_end()); }
                    if rows.len() > 5000 { println!("      … {} more row(s) not printed", rows.len() - 5000); }
                } else {
                    println!("  {name}  ({} bytes, a list bundle -- not a csv)", bytes.len());
                }
            }
        }
        "empty-answers" => {
            // empty-answers <lib> <query> [max bytes]: every model holding a record of <query> whose payload is at
            // most <max bytes> (default 256), with the argument it answers. **A recorded EMPTY answer is the thing
            // that cannot be told apart from a real one by reading the log**: the open replays it and never looks
            // at the live source, and `OKLIB_REFRESH` does not help, because it is honoured only while recording.
            // Written for 2026-12-17, where the library held `meshes_for_maindata(kea) = 68 bytes` for a hair
            // accessory of a third-party mod while the mod's own bundle had the mesh all along.
            let lib = lib.ok_or("library directory required")?;
            let query = args.get(2).cloned().ok_or("query required (e.g. meshes_for_maindata)")?;
            let limit: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(256);
            let mut hits = 0usize;
            let mut models = 0usize;
            let shards = std::fs::read_dir(lib.join("models")).map_err(|e| e.to_string())?;
            for shard in shards.flatten() {
                let Ok(files) = std::fs::read_dir(shard.path()) else { continue };
                for file in files.flatten() {
                    let path = file.path();
                    let Some(id) = path.file_stem().and_then(|s| s.to_str()).and_then(id_from_hex) else { continue };
                    models += 1;
                    let model = load_model(&path, false);
                    for ((q, arg), loc) in &model.entries {
                        if *q != query { continue; }
                        let size: u32 = match loc {
                            Loc::Packed(_, n) => *n,
                            Loc::Chunks(parts) => parts.iter().map(|(_, n)| *n).sum(),
                        };
                        if size <= limit {
                            hits += 1;
                            println!("OKLIB EMPTY {} {} bytes={size} args={}", hex(&id), q, describe_args(arg));
                        }
                    }
                }
            }
            println!("OKLIB EMPTY done: {hits} record(s) of {query} at most {limit} bytes, over {models} model(s)");
        }
        "shared-ignore" | "split-local" => {
            // shared-ignore <lib> [shared mods list]: writes <lib>/models/.gitignore, the list of the library's models
            //   that are not shared resources (the old file name is kept; the whole library is out of version control
            //   since 2026-11-04). A model is shared when one of its sources is the original game (not under mods/) or
            //   a listed shared mod (Tools/base_library_shared_mods.txt: "folder/", "zip|bundle" or "zip" lines);
            //   every other model (third-party mods, models no source names) is listed. See
            //   Docs/BASE_LIBRARY_SHARED_RESOURCES_PLAN.md.
            // split-local <lib> [local library]: the same rule, the models that stay out moved (with their edits) into
            //   the local library (OK_LOCAL_LIBRARY, else local_v1 beside the library), where oklib::model_file finds them.
            let lib = lib.ok_or("library directory required")?;
            let split = command == "split-local";
            let local = split.then(|| args.get(2).map(PathBuf::from).or_else(|| local_libraries(&lib).into_iter().next())
                .unwrap_or_else(|| lib.parent().unwrap_or(&lib).join("local_v1")));
            let list = args.get(if split { 3 } else { 2 }).map(PathBuf::from).unwrap_or_else(|| {
                lib.parent().and_then(Path::parent).and_then(Path::parent).unwrap_or(&lib).join("Tools").join("base_library_shared_mods.txt")
            });
            let shared: Vec<String> = std::fs::read_to_string(&list).map_err(|e| format!("{}: {e}", list.display()))?
                .lines().map(|l| l.trim().replace('\\', "/").to_ascii_lowercase()).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
            // Bundles under a zipmod's abdata/list/ are read by every card's item catalog scan: shared as well.
            let matches = |lines: &[String], label: &str| !label.starts_with("mods/") || label.contains("|abdata/list/")
                || lines.iter().any(|s| {
                    if s.ends_with('/') { label.starts_with(s.as_str()) }
                    else if s.contains('|') { label == s }
                    else { label.strip_prefix(s.as_str()).is_some_and(|rest| rest.starts_with('|')) }
                });
            // Two questions, two answers (2026-11-24, Docs/CARD_OPEN_PERF_20261117.md 第九節):
            //
            //   * `shared_mods.txt` (every line) says which **archives** the library may serve, so a card sealed
            //     against it need not carry their bundles. `mods/` makes that the whole tree.
            //   * `models/.gitignore` says whose **recorded answers** may be reused for another card. That is a
            //     different question: a record's key is (model, method, args) while its value can also depend on the
            //     clothing states the open asked for, the narrowed mods view and what was in view, so an answer the
            //     library recorded for one card can be the wrong -- quietly narrower -- answer for another. Measured:
            //     with the whole tree shared both ways, C049 outfits 1 and 6 lost o_thihisocks_thigh_R, no gap.
            //
            // So the models' side ignores the whole-tree line: a model only third-party mods use keeps answering from
            // the card's own pack, as before, while its archive may still come from the library.
            let answer_lines: Vec<String> = shared.iter().filter(|l| l.as_str() != "mods/").cloned().collect();
            let whole_tree = shared.len() != answer_lines.len();
            let is_shared = |label: &str| matches(&answer_lines, label);
            // Before anything of the library is active: `build` reads the installation's archives, and a library
            // replay in this process answers zip reads from the library's own records instead -- which silently
            // produced a damaged index (a truncated GUID "youbi. bikke" for "kiyoubi. bikke", and the card's own
            // "kiyoubi. illya" missing altogether, so the reader reported it as a gap).
            write_mods_index(game, &lib)?;
            crate::gamefs::activate(crate::gamefs::Mode::Replay, &lib, &lib)?;
            let labels = crate::gamefs::model_labels();
            crate::gamefs::deactivate();
            let (mut kept, mut kept_bytes, mut out_bytes, mut unnamed) = (0usize, 0u64, 0u64, 0usize);
            let mut excluded: Vec<String> = Vec::new();
            // What split-local moves: models every recorded source of which is a third-party mod (one no source names
            // may be another checkout's shared model and stays).
            let mut third_party: Vec<String> = Vec::new();
            let mut shards: Vec<_> = std::fs::read_dir(lib.join("models")).map_err(|e| e.to_string())?.flatten().filter(|e| e.path().is_dir()).collect();
            shards.sort_by_key(|e| e.file_name());
            for shard in shards {
                let mut files: Vec<_> = std::fs::read_dir(shard.path()).map_err(|e| e.to_string())?.flatten().collect();
                files.sort_by_key(|e| e.file_name());
                for f in files {
                    let name = f.file_name().to_string_lossy().into_owned();
                    let Some(id) = name.strip_suffix(".okmodel").and_then(id_from_hex) else { continue };
                    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
                    let sources = labels.get(&id).map(Vec::as_slice).unwrap_or(&[]);
                    if sources.is_empty() { unnamed += 1; }
                    // A model no source names stays on the shared side, the same reading as split-local's (it may be
                    // another checkout's shared model). Until 2026-11-24 this branch excluded it, so the two rules in
                    // this one command contradicted each other; 39 models were affected.
                    if sources.is_empty() || sources.iter().any(|l| is_shared(l)) { kept += 1; kept_bytes += len; }
                    else {
                        out_bytes += len;
                        excluded.push(format!("/{}/{name}", shard.file_name().to_string_lossy()));
                        if !sources.is_empty() { third_party.push(excluded.last().unwrap().clone()); }
                        if std::env::var_os("OKLIB_SHARED_VERBOSE").is_some() { println!("OKLIB EXCLUDED {name}\t{}", sources.join(" ; ")); }
                    }
                }
            }
            let mut text = String::from("# Generated by `ok-extract <game> --oklib shared-ignore <lib>` from Tools/base_library_shared_mods.txt.\n\
                # The models whose **recorded answers** may not be reused for another card: the ones only third-party mods\n\
                # use (a model with no recorded source stays on the shared side). The original game, the uncensor bodies\n\
                # and the listed shared mods are shared. The file keeps its old name; the base library is not in version\n\
                # control. Docs/BASE_LIBRARY_SHARED_RESOURCES_PLAN.md, Docs/CARD_OPEN_PERF_20261117.md 第九節.\n");
            if whole_tree {
                text.push_str("# The list has a whole-tree `mods/` line, which this file deliberately ignores: that line says the\n\
                    # library may serve those ARCHIVES (so a card need not carry their bundles), not that its recorded answers\n\
                    # about them hold for another card. An answer's value also depends on what its key does not carry.\n");
            }
            for e in &excluded { text.push_str(e); text.push('\n'); }
            if let Some(local) = &local {
                let (mut moved, mut moved_bytes) = (0usize, 0u64);
                for e in &third_party {
                    let from = lib.join("models").join(e.trim_start_matches('/'));
                    let Some(stem) = from.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".okmodel")).map(str::to_owned) else { continue };
                    let to_dir = local.join("models").join(&stem[..2]);
                    std::fs::create_dir_all(&to_dir).map_err(|e| format!("{}: {e}", to_dir.display()))?;
                    // The model and what sits beside it under its name (edits, their assets).
                    for f in std::fs::read_dir(from.parent().unwrap()).map_err(|e| e.to_string())?.flatten() {
                        let name = f.file_name().to_string_lossy().into_owned();
                        if !name.starts_with(&stem) { continue; }
                        let target = to_dir.join(&name);
                        if target.exists() { return Err(format!("{} already in the local library", target.display())); }
                        if name.ends_with(".okmodel") { moved += 1; moved_bytes += f.metadata().map(|m| m.len()).unwrap_or(0); }
                        std::fs::rename(f.path(), &target).map_err(|e| format!("{} -> {}: {e}", f.path().display(), target.display()))?;
                    }
                }
                let marker = local.join("README.txt");
                if !marker.is_file() {
                    std::fs::write(&marker, "OK local library: models only third-party mods use (character and Studio mods), moved out of the\n\
                        shared base library by `ok-extract <game> --oklib split-local <lib>`. Never in version control.\n").map_err(|e| e.to_string())?;
                }
                println!("OKLIB LOCAL moved={moved} ({:.2} GB) into {}", moved_bytes as f64 / 1e9, local.display());
            }
            std::fs::write(lib.join("models").join(".gitignore"), text).map_err(|e| e.to_string())?;
            // The library carries its list: an OK card's strict open (okstrict.rs) tells shared mods by it, also where
            // the project's Tools folder is not (a packaged game).
            std::fs::copy(&list, lib.join("shared_mods.txt")).map_err(|e| format!("{}: {e}", list.display()))?;
            write_mods_index(game, &lib)?;
            println!("OKLIB SHARED kept={kept} ({:.2} GB) excluded={} ({:.2} GB) without_source={unnamed}",
                kept_bytes as f64 / 1e9, excluded.len(), out_bytes as f64 / 1e9);
        }
        "mods-index" => {
            // mods-index <lib>: just the tree's two maps, for when mods were installed or removed.
            write_mods_index(game, &lib.ok_or("library directory required")?)?;
        }
        "installed-mods-index" => {
            let r = crate::modsindex::prepare_installation(&game.join("mods"), args.iter().any(|arg| arg == "--force"))?;
            println!("OKMODS installed index archives={} guids={} overrides={} millis={}", r.archives, r.guid_rows, r.override_rows, r.millis);
        }
        "portable-mods-index" => {
            let lib = lib.ok_or("library directory required")?;
            let db = lib.join(crate::modsindex::DB_FILE);
            let conn = rusqlite::Connection::open_with_flags(&db, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)
                .map_err(|e| format!("{}: {e}", db.display()))?;
            conn.execute_batch("DELETE FROM meta WHERE key='mods_dir'; VACUUM;")
                .map_err(|e| format!("{}: {e}", db.display()))?;
        }
        "resources-check" => {
            // resources-check <lib> [--want-min N] [--want-max N] [--selftest] [--quiet]
            // Exit code 0 compatible (warnings included), 2 something blocks, 1 the command itself failed. The JSON is
            // stdout, the Chinese summary stderr: launchers print the summary, the packaging self-check reads the JSON.
            let lib = lib.ok_or("library directory required")?;
            let flag = |name: &str| args.iter().any(|a| a == name);
            let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1))
                .and_then(|v| v.parse::<u32>().ok());
            let want = crate::resources::wanted(value("--want-min"), value("--want-max"));
            // The game directory only decides `mods_index_foreign`; an explicit X:/NoGame style root has no mods tree
            // and is simply not asked about.
            let game = (game.join("mods").is_dir()).then(|| game.to_path_buf());
            let json = crate::resources::check_json(&lib, game.as_deref(), want, flag("--selftest"));
            println!("{}", serde_json::to_string_pretty(&json).map_err(|e| e.to_string())?);
            if !flag("--quiet") {
                let problems = crate::resources::check(&lib, game.as_deref(), want, flag("--selftest"));
                eprint!("{}", crate::resources::summary(&problems));
            }
            if json["ok"].as_bool() != Some(true) { std::process::exit(2); }
        }
        "resources-stamp" => {
            // resources-stamp [<lib>] [--program]: the values the packaging scripts copy. They never parse a library
            // format themselves (§1.2), so this is the only place that knows where those numbers live.
            let lib = if args.iter().any(|a| a == "--program") { None } else { lib };
            println!("{}", serde_json::to_string_pretty(&crate::resources::stamp_json(lib.as_deref()))
                .map_err(|e| e.to_string())?);
        }
        "sources" => {
            // sources <lib>: what the observation index holds, by kind and extension.
            let lib = lib.ok_or("library directory required")?;
            crate::gamefs::activate(crate::gamefs::Mode::Replay, &lib, &lib)?;
            for (kind, ext, count, bytes) in crate::gamefs::summary() { println!("OKLIB SOURCES {kind:8} {ext:12} {count:7} {bytes:12}"); }
            crate::gamefs::deactivate();
        }
        "parts" => {
            // parts <preview>: index, name and texture names of each part.
            let v = crate::session::preview_json(&std::fs::read(args.get(1).ok_or("preview required")?).map_err(|e| e.to_string())?)?;
            for (i, p) in v["session"]["parts"].as_array().cloned().unwrap_or_default().iter().enumerate() {
                println!("{i}	{}	{}	{}", p["name"].as_str().unwrap_or(""), p["texture_name"].as_str().unwrap_or(""), p["role"].as_str().unwrap_or(""));
            }
        }
        "model" => {
            // model <lib> <id hex>: records of one model; directories and plans in full.
            let lib = lib.ok_or("library directory required")?;
            let id = args.get(2).and_then(|h| id_from_hex(h)).ok_or("model id required")?;
            let path = model_file(&lib, &id);
            let model = load_model(&path, false);
            let handle = File::open(&path).map_err(|e| e.to_string())?;
            let mut keys: Vec<_> = model.entries.keys().cloned().collect();
            keys.sort();
            for (q, a) in keys {
                let raw = read_loc(&handle, &model.entries[&(q.clone(), a.clone())]).unwrap_or_default();
                let detail = match q.as_str() {
                    "prefab_directory" => bincode::deserialize::<crate::unity::PrefabDirectory>(&raw).map(|d| format!("{d:?}")).unwrap_or_default(),
                    "prefab_sun_light" => bincode::deserialize::<crate::unity::PrefabSunLight>(&raw).map(|d| format!("{d:?}")).unwrap_or_default(),
                    "prefab_hierarchy" => bincode::deserialize::<crate::pose::PrefabHierarchy>(&raw).map(|h| h.nodes.iter().enumerate().map(|(i, n)| format!("{i}:{}<{}", n.name, n.parent)).collect::<Vec<_>>().join(" ")).unwrap_or_default(),
                    "texture_directory2" => crate::unity::with_texture_plans(|| bincode::deserialize::<crate::unity::TexDirectory>(&raw)).map(|d| format!("{d:?}")).unwrap_or_default(),
                    "meshes_for_maindata" => crate::unity::with_texture_plans(|| bincode::deserialize::<(Vec<crate::unity::ExtractedMesh>, Vec<(i64, Vec<String>)>)>(&raw))
                        .map(|(m, _)| m.iter().map(|m| format!("{} plan={:?} extra={:?}", m.name, m.texture_plan, m.shader_extra_textures.keys().collect::<Vec<_>>())).collect::<Vec<_>>().join(" ; ")).unwrap_or_default(),
                    _ => format!("{} bytes", raw.len()),
                };
                println!("{q}	{}	{}", describe_args(&a), if detail.len() > 1500 { &detail[..1500] } else { &detail });
            }
        }
        "probe-mesh" => {
            // probe-mesh <lib> <id hex> <main_data>: replayed meshes and their texture fields.
            let lib = lib.ok_or("library directory required")?;
            let id = args.get(2).and_then(|h| id_from_hex(h)).ok_or("model id required")?;
            ensure_library(&lib)?;
            let parsed = crate::unity::parse_bundle_cached(token(&id));
            let (meshes, _) = parsed.meshes_for_maindata(args.get(3).map(String::as_str).unwrap_or(""));
            for m in &meshes {
                println!("{} tex={:?} detail={:?} normal={:?} extra={:?}", m.name, m.texture_png.as_ref().map(|v| v.len()), m.detail_mask_png.as_ref().map(|v| v.len()),
                    m.normal_map_png.as_ref().map(|v| v.len()), m.shader_extra_textures.iter().map(|(k, v)| (k.clone(), v.len())).collect::<Vec<_>>());
            }
            println!("misses={:?}", active().map(|s| s.missing_list()));
        }
        "model-diff" => crate::okmodel_view::diff_cli(&lib.ok_or("library directory required")?, args.get(2).ok_or("model id required")?,
            args.get(3).ok_or("prefab required")?, Path::new(args.get(4).ok_or("card required")?))?,
        "model-texture" => {
            // model-texture <lib> <id> <texture> <out.png>
            let lib = lib.ok_or("library directory required")?;
            let id = id_from_hex_pub(args.get(2).ok_or("model id required")?).ok_or("bad model id")?;
            let view = crate::okmodel_view::ModelView::open(&lib, id)?;
            let name = args.get(3).ok_or("texture name required")?;
            let png = view.texture_png(name).ok_or_else(|| format!("texture {name}: no image"))?;
            std::fs::write(args.get(4).ok_or("output required")?, &png).map_err(|e| e.to_string())?;
            println!("{name}: {} bytes", png.len());
        }
        "studio-catalog" => {
            // Rewrites studio_items.json from the game lists and bundles (as a full convert does), nothing else.
            let lib = lib.ok_or("library directory required")?;
            let mut studio = crate::studio_items::catalog(game);
            let unresolved = crate::studio_items::resolve_models(game, &mut studio);
            crate::studio_items::write(&lib, &studio)?;
            println!("OKCONVERT studio items={} with components={} unresolved={unresolved}", studio.items.len(), studio.items.iter().filter(|i| i.line_width.is_some()).count());
        }
        "studio-names" => {
            // studio-names <lib>: the eye and hand pattern names (character list, HandAnime) into studio_items.json.
            let (eyes, hands) = crate::studio_items::add_names(game, &lib.ok_or("library directory required")?)?;
            println!("OKCONVERT studio names eyes={eyes} hands={hands}");
        }
        "studio-mods" => {
            // studio-mods <lib> [scene folder [threads]]: the zipmods' Studio items (GUID + slot -> library model) into
            // studio_mod_items.json; with a scene folder, the bundles of the mod items its scenes use converted first.
            let lib = lib.ok_or("library directory required")?;
            if let Some(scenes) = args.get(2) {
                let threads = args.get(3).and_then(|t| t.parse().ok()).unwrap_or(6);
                let (used, converted, still) = crate::studio_items::convert_scene_mod_items(game, &lib, std::path::Path::new(scenes), threads)?;
                println!("OKCONVERT studio scene mod items={used} bundles converted={converted} still without model={still}");
            } else {
                let (items, missing) = crate::studio_items::add_mod_items(game, &lib)?;
                println!("OKCONVERT studio mod items={items} without library model={missing}");
            }
            let (filters, missing) = crate::studio_items::record_mod_filters(game, &lib)?;
            println!("OKCONVERT studio mod filters recorded={filters} missing={missing}");
        }
        "shader-states" => {
            // shader-states <lib> [threads]: every game and zipmod shader's cull and outline pass into shader_states.json.
            let threads = args.get(2).and_then(|t| t.parse().ok()).unwrap_or(6);
            let (bundles, shaders, conflicts) = crate::shader_states::convert(game, &lib.ok_or("library directory required")?, threads)?;
            println!("OKCONVERT shader states bundles={bundles} shaders={shaders} conflicting names={conflicts}");
        }
        "shader-prop" => {
            // shader-prop <property filter> [bundle filter] [threads]: the declaration (type, flags, defaults).
            let (name, bundle) = (args.get(1).map_or("", String::as_str), args.get(2).map_or("", String::as_str));
            let threads = args.get(3).and_then(|t| t.parse().ok()).unwrap_or(8);
            let (bundles, shaders) = crate::shader_states::property_decl(game, name, bundle, threads)?;
            println!("OKSHADERPROP bundles={bundles} declarations={shaders} name={name:?} bundle={bundle:?}");
        }
        "shader-space" => {
            // shader-space <name filter> [bundle filter] [threads]: the colour space baked into the game's own programs.
            // The arm's own arguments start at 1 (0 is the subcommand): arms that take a library read it from 1.
            let (name, bundle) = (args.get(1).map_or("", String::as_str), args.get(2).map_or("", String::as_str));
            let threads = args.get(3).and_then(|t| t.parse().ok()).unwrap_or(8);
            let (bundles, shaders) = crate::shader_states::color_space(game, name, bundle, threads)?;
            println!("OKSHADERSPACE bundles={bundles} shaders={shaders} name={name:?} bundle={bundle:?}");
        }
        "studio-mod-nodes" => {
            // studio-mod-nodes <lib> <scene folder> [threads]: node trees, render cameras and screens of the scenes' mod items.
            let lib = lib.ok_or("library directory required")?;
            let threads = args.get(3).and_then(|t| t.parse().ok()).unwrap_or(6);
            crate::studio_items::record_scene_mod_nodes(game, &lib, std::path::Path::new(args.get(2).ok_or("scene folder required")?), threads)?;
        }
        "studio-child-anims" => crate::studio_child_animation::convert(game, &lib.ok_or("library directory required")?)?,
        // h-items <lib>: the H caress items (HandCtrl: hands, fingers, tongue, toys; prefabs with an Animator of their own)
        // into the library and h/caress_items.json.
        "h-items" => println!("OKCONVERT h caress items={}", crate::skinned_item::record_caress_items(game, &lib.ok_or("library directory required")?)?),
        "studio-check" => crate::studio_items::check(&lib.ok_or("library directory required")?)?,
        "studio-images" => println!("OKCONVERT studio images copied={}", crate::studio_items::copy_user_images(game, &lib.ok_or("library directory required")?)?),
        // saturation-lut <dir>: the KKS display colour transform (BetterColorPicker's table, inverted) as
        // <dir>/KKSDefaultSaturationLUT.png and KKSDefaultSaturationLUT16.png (normally Content/KKPreview).
        "saturation-lut" => println!("OKCONVERT saturation lut from={}", crate::saturation_lut::convert(game, &lib.ok_or("output directory required")?)?),
        "studio-sky" => println!("OKCONVERT studio sky patterns={}", crate::studio_sky::convert(game, &lib.ok_or("library directory required")?)?),
        #[cfg(feature = "studio-sounds")]
        "studio-sounds" => {
            // studio-sounds <lib>: the Studio BGM list into studio_items.json and each clip as studio/bgm/<clip>.ogg.
            let (written, kept, failed) = crate::studio_sounds::convert(game, &lib.ok_or("library directory required")?)?;
            println!("OKCONVERT studio bgm written={written} kept={kept} failed={failed}");
        }
        #[cfg(feature = "studio-sounds")]
        "studio-voices" => {
            // studio-voices <lib>: the Studio character voice lists into studio_voices.json and each clip as studio/voice/<clip>.ogg.
            let (written, kept, failed) = crate::studio_sounds::convert_voices(game, &lib.ok_or("library directory required")?)?;
            println!("OKCONVERT studio voices written={written} kept={kept} failed={failed}");
        }
        #[cfg(feature = "studio-sounds")]
        "h-sounds" => {
            // h-sounds <lib>: the original H sound effects (HSeCtrl) into h/se.json and each clip as h/se/<clip>.ogg.
            let (written, kept, failed) = crate::studio_sounds::convert_h_sounds(game, &lib.ok_or("library directory required")?)?;
            println!("OKCONVERT h sounds written={written} kept={kept} failed={failed}");
        }
        #[cfg(feature = "studio-sounds")]
        "h-voices" => {
            // h-voices <lib>: the H breathing and voice tables into h/voice/h_breath_index.json and every H voice clip as
            // h/voice/audio/c<NN>/h/<clip>.ogg (the voice root KKHvoice.cpp reads).
            let (written, kept, failed) = crate::studio_sounds::convert_h_voices(game, &lib.ok_or("library directory required")?)?;
            println!("OKCONVERT h voices written={written} kept={kept} failed={failed}");
        }
        "studio-environments" => println!("OKCONVERT studio map environments={}", crate::studio_sky::convert_map_environments(game, &lib.ok_or("library directory required")?)?),
        "studio-reflections" => println!("OKCONVERT studio map reflections={}", crate::studio_sky::convert_map_reflections(game,&lib.ok_or("library directory required")?)?),
        "studio-nodes" => crate::studio_items::record_hierarchies(game, &lib.ok_or("library directory required")?, args.get(2).and_then(|t| t.parse().ok()).unwrap_or(6))?,
        "studio-standard-textures" => crate::studio_items::record_standard_map_textures(game, &lib.ok_or("library directory required")?, args.get(2).map(String::as_str))?,
        "anim-convert" => {
            // The sampling character: a card, or "-" / nothing for the game's default character (reproducible bytes).
            let card = args.get(2).filter(|c| !c.is_empty() && *c != "-").map(std::path::PathBuf::from);
            let filter = args.get(3).map(String::as_str).filter(|f| !f.is_empty() && *f != "all");
            let threads = args.get(4).and_then(|t| t.parse().ok()).unwrap_or(6);
            let c = crate::studio_anims::convert(&lib.ok_or("library directory required")?, game, card.as_deref(), filter, threads)?;
            println!("OKANIM catalogue {} animations, {} with files", c.anims.len(), c.anims.iter().filter(|a| !a.file.is_empty()).count());
        }
        // anim-pack <lib>: the H motion variants studio_anims.json lists into anims/studio_variants.okpack.
        "anim-pack" => {
            let (n, bytes) = crate::studio_anims::pack_variants(&lib.ok_or("library directory required")?)?;
            println!("OKANIM {n} variants in {} ({bytes} bytes)", crate::studio_anims::variant_pack::FILE);
        }
        "scene-stats" => {
            let s = crate::studio_scene::stats(&lib.ok_or("library directory required")?, std::path::Path::new(args.get(2).ok_or("scene folder required")?))?;
            let mut top: Vec<_> = s.fk_item_ids.iter().collect(); top.sort_by(|a, b| b.1.cmp(a.1));
            println!("SCENES fk_items={} distinct={} top={:?}", s.fk_items, top.len(), &top[..top.len().min(12)]);
            println!("SCENES main_cameras={}", s.main_cameras);
            println!("SCENES routes_moving={} routes_moved_start={}", s.routes_moving, s.routes_moved_start);
            println!("SCENES files={} parsed={} characters={} items={} vanilla_items={} mod_items={} lights={} folders={} routes={} cameras={} texts={}", s.files, s.parsed, s.characters, s.items, s.vanilla_items, s.mod_items, s.lights, s.folders, s.routes, s.cameras, s.texts);
            println!("SCENES maps {:?}", s.maps);
            for (f, e) in &s.failed { println!("SCENES FAILED {f}: {e}"); }
        }
        "scene-export" => {
            // scene-export <scene png> <card dir>: the KStudio scene as the importer's JSON (cards written to the dir).
            let scene = args.get(2).ok_or("scene png required")?;
            let dir = std::path::PathBuf::from(args.get(3).ok_or("card directory required")?);
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            println!("{}", crate::studio_scene::export(std::path::Path::new(scene), &dir)?);
        }
        "model-view" => crate::okmodel_view::cli(&lib.ok_or("library directory required")?, args.get(2).ok_or("model id required")?, args.get(3).map(String::as_str))?,
        "diff" => {
            let a = std::fs::read(args.get(1).ok_or("two preview files")?).map_err(|e| e.to_string())?;
            let b = std::fs::read(args.get(2).ok_or("two preview files")?).map_err(|e| e.to_string())?;
            let (a, b) = (crate::session::preview_json(&a)?, crate::session::preview_json(&b)?);
            let mut out = Vec::new();
            diff_json(&a, &b, String::new(), &mut out);
            println!("OKLIB DIFF {} difference(s)", out.len());
            // Which parts differ, by name (differences inside one part repeat its index).
            let mut parts: BTreeMap<usize, usize> = BTreeMap::new();
            for line in &out { if let Some(i) = line.strip_prefix(".session.parts[").and_then(|r| r.split(']').next()).and_then(|n| n.parse().ok()) { *parts.entry(i).or_default() += 1; } }
            let name = |v: &serde_json::Value, i: usize| v["session"]["parts"][i]["name"].as_str().unwrap_or("?").to_owned();
            for (i, n) in &parts { println!("  part[{i}] {} / {}: {n} difference(s)", name(&a, *i), name(&b, *i)); }
            for line in out.iter().take(60) { println!("  {line}"); }
        }
        "live" => {
            for card in &args[1..] {
                let card = Path::new(card);
                let (digest, parts, bytes) = live_digest(game, card)?;
                if let Some(dir) = std::env::var_os("OKLIB_KEEP") { let _ = std::fs::write(Path::new(&dir).join(format!("{}.live.okpreview", card_key(card))), &bytes); }
                println!("OKLIB LIVE {} parts={parts} digest={digest}", card_key(card));
            }
        }
        _ => return Err("usage: --oklib convert|record|replay|live|diff|probe|models|sources ...".into()),
    }
    Ok(())
}

#[cfg(test)]
mod ok_card_edit_tests {
    use super::*;
    /// Editing an OK card (wearing another card's outfit) and saving it makes a clean OK card again: reopened from OK
    /// data alone it equals the edited card in game mode, and its recorded digest is that session.
    #[test]
    #[ignore = "reads the KKS installation, the base library and converted OK cards"]
    fn edited_ok_card_is_made_again_and_reopens_from_ok_data() {
        let game = &crate::test_support::game_path("");
        let lib = PathBuf::from(crate::repo_root().join("Content/IndependentResources/base_v1").to_string_lossy().into_owned());
        let cards = crate::repo_root().join("Content/CharacterCards/CrowdAPNG");
        if !game.is_dir() || !cards.join("C001.png").is_file() { return; }
        let work = std::env::temp_dir().join(format!("ok-card-edit-{}", std::process::id()));
        std::fs::create_dir_all(&work).unwrap();
        let clothes = work.join("outfit.okclothes");
        crate::okclothes::file::export(&cards.join("C002.png"), 0, &clothes).unwrap();
        let worn = work.join("worn.png");
        crate::okclothes::file::wear_file(&cards.join("C001.png"), &clothes, 0, &worn).unwrap();
        assert!(is_library_card(&worn), "wearing keeps the OK chunks (stale until made again)");
        // Game mode of the edited card data.
        let plain = work.join("plain.png");
        std::fs::write(&plain, strip_ok_chunks(&std::fs::read(&worn).unwrap()).unwrap()).unwrap();
        deactivate(); crate::gamefs::deactivate();
        let live = session_digest(game, &plain).unwrap().0;
        // Made again, then reopened from the library and its own pack only.
        let (digest, _, bytes, _) = remake_ok_card(&lib, game, &worn).unwrap();
        let ok = work.join("ok.png");
        std::fs::write(&ok, &bytes).unwrap();
        assert!(png_has_chunk(&bytes, CARD_CHUNK) && !png_has_chunk(&bytes, b"okPv"));
        ensure_library(&lib).unwrap();
        crate::gamefs::set_fallback(Vec::new());
        let closed = session_digest(&lib, &ok).unwrap().0;
        eprintln!("edited OK card live={live} made={digest} closed={closed}");
        assert_eq!(digest, live, "made from the library + zipmods = game mode");
        assert_eq!(closed, live, "reopened from OK data = game mode");
        assert_eq!(library_card_digest(&ok).as_deref(), Some(live.as_str()));
        let _ = std::fs::remove_dir_all(&work);
    }
}

#[cfg(test)]
mod card_identity_tests {
    use super::*;
    fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut c = kind.to_vec(); c.extend_from_slice(data);
        let mut out = (data.len() as u32).to_be_bytes().to_vec(); out.extend_from_slice(&c); out.extend_from_slice(&crc32fast::hash(&c).to_be_bytes()); out
    }
    fn png(parts: &[Vec<u8>], tail: &[u8]) -> Vec<u8> {
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        for p in parts { out.extend_from_slice(p); }
        out.extend_from_slice(&chunk(b"IEND", b"")); out.extend_from_slice(tail); out
    }
    /// A remade card keeps the identity it had; okVo does not count; strip_ok_chunks drops okId.
    #[test]
    fn identity_survives_a_new_pack() {
        let old = png(&[chunk(b"IHDR", &[0; 13]), chunk(CARD_CHUNK, b"{}"), chunk(PACK_CHUNK, b"old")], b"card data");
        let id = card_identity(&old).unwrap();
        assert_eq!(id.len(), 64);
        let voiced = png(&[chunk(b"IHDR", &[0; 13]), chunk(CARD_CHUNK, b"{}"), chunk(PACK_CHUNK, b"old"), chunk(b"okVo", b"voice")], b"card data");
        assert_eq!(card_identity(&voiced).unwrap(), id, "a voice chunk does not change her identity");
        let remade = png(&[chunk(b"IHDR", &[0; 13]), chunk(CARD_CHUNK, b"{\"v\":2}"), chunk(PACK_CHUNK, b"new pack")], b"card data");
        assert_ne!(card_identity(&remade).unwrap(), id);
        let kept = keep_identity(&old, remade).unwrap();
        assert_eq!(card_identity(&kept).unwrap(), id);
        let again = keep_identity(&kept, png(&[chunk(b"IHDR", &[0; 13]), chunk(CARD_CHUNK, b"{\"v\":3}")], b"card data")).unwrap();
        assert_eq!(card_identity(&again).unwrap(), id, "made again from a remade card");
        assert!(png_chunk(&strip_ok_chunks(&kept).unwrap(), IDENTITY_CHUNK).is_none());
        let original = png(&[chunk(b"IHDR", &[0; 13])], b"card data");
        assert_eq!(keep_identity(&original, old.clone()).unwrap(), old, "a first conversion has no identity to keep");
    }
}

#[cfg(test)]
mod concurrent_open_tests {
    /// Pack-carrying OK cards opened at once (each with its own PackScope) build exactly what they build one at a time,
    /// and faster. OK_PHYS_CARDS: a folder of OK cards (default CrowdAPNG), OK_OPEN_CARDS cards (default 16).
    ///   cargo test --release --lib concurrent_card_opens -- --ignored --nocapture --test-threads=1
    #[test]
    #[ignore]
    fn concurrent_card_opens() {
        std::env::set_var("OK_NOCACHE", "1");
        if std::env::var("OK_BUILTIN_RESOURCES").is_err() { std::env::set_var("OK_BUILTIN_RESOURCES", crate::repo_root().join("Content/IndependentResources/v1").to_string_lossy().into_owned()); }
        if std::env::var("OK_BASE_LIBRARY").is_err() { std::env::set_var("OK_BASE_LIBRARY", crate::repo_root().join("Content/IndependentResources/base_v1").to_string_lossy().into_owned()); }
        let dir = std::env::var("OK_PHYS_CARDS").unwrap_or_else(|_| crate::repo_root().join("Content/CharacterCards/CrowdAPNG").to_string_lossy().into_owned().into());
        let count: usize = std::env::var("OK_OPEN_CARDS").ok().and_then(|v| v.parse().ok()).unwrap_or(16);
        let mut cards: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "png") && !p.file_name().unwrap().to_string_lossy().starts_with('.')).collect();
        cards.sort();
        cards.truncate(count);
        let open = |card: &std::path::Path| -> Vec<u8> {
            let (game, path) = (std::ffi::CString::new("").unwrap(), std::ffi::CString::new(card.to_string_lossy().as_bytes()).unwrap());
            let mut out: *mut crate::session::OkSession = std::ptr::null_mut();
            let mut err = vec![0i8; 2048];
            let status = unsafe { crate::ffi::session_open(game.as_ptr(), path.as_ptr(), 0, &mut out, err.as_mut_ptr(), err.len() as i32) };
            assert!(status == 0 && !out.is_null(), "{}: open failed", card.display());
            let s = unsafe { Box::from_raw(out) };
            s.to_preview_bytes().expect("preview bytes")
        };
        // Warm the process (catalogs, mods tree) once, then one at a time.
        let _ = open(&cards[0]);
        let t = std::time::Instant::now();
        let serial: Vec<Vec<u8>> = cards.iter().map(|c| open(c)).collect();
        let serial_s = t.elapsed().as_secs_f64();
        let t = std::time::Instant::now();
        let parallel: Vec<Vec<u8>> = std::thread::scope(|scope| {
            let handles: Vec<_> = cards.iter().map(|c| scope.spawn(move || open(c))).collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let parallel_s = t.elapsed().as_secs_f64();
        let mut differ = Vec::new();
        for ((c, a), b) in cards.iter().zip(&serial).zip(&parallel) { if a != b { differ.push(c.file_name().unwrap().to_string_lossy().to_string()); } }
        println!("{} cards: one at a time {serial_s:.1} s ({:.2} s each), all at once {parallel_s:.1} s; differing: {differ:?}", cards.len(), serial_s / cards.len() as f64);
        assert!(differ.is_empty(), "opens at once differ from one at a time: {differ:?}");
    }
}

#[cfg(test)]
mod pack_record_tests {
    /// A pack record's bincode bytes are those of the plain tuple it replaced (cards written before read the same).
    #[test]
    fn pack_records_keep_the_tuple_encoding() {
        let id: super::Id = [7u8; 16];
        let old = vec![(id, "query".to_string(), vec![1u8, 2, 3], (0..1000u32).map(|v| v as u8).collect::<Vec<u8>>())];
        let new: Vec<super::PackRecord> = old.iter().map(|(a, b, c, d)| super::PackRecord(*a, b.clone(), c.clone(), d.clone())).collect();
        let (old_bytes, new_bytes) = (bincode::serialize(&old).unwrap(), bincode::serialize(&new).unwrap());
        assert_eq!(old_bytes, new_bytes);
        let back: Vec<super::PackRecord> = bincode::deserialize(&old_bytes).unwrap();
        assert_eq!((back[0].2.clone(), back[0].3.clone()), (old[0].2.clone(), old[0].3.clone()));
    }
}

#[cfg(test)]
mod open_timing_tests {
    /// How long one OK card opens without the open cache, one after another in one process (the first also warms the
    /// process: catalogs, the mods tree). OK_OPEN_NAMES: CrowdAPNG card names (default C009,C001,C049,C020).
    ///   OK_PROFILE=1 cargo test --release --lib crowd_card_open_seconds -- --ignored --nocapture --test-threads=1
    #[test]
    #[ignore]
    fn crowd_card_open_seconds() {
        std::env::set_var("OK_NOCACHE", "1");
        if std::env::var("OK_BUILTIN_RESOURCES").is_err() { std::env::set_var("OK_BUILTIN_RESOURCES", crate::repo_root().join("Content/IndependentResources/v1").to_string_lossy().into_owned()); }
        if std::env::var("OK_BASE_LIBRARY").is_err() { std::env::set_var("OK_BASE_LIBRARY", crate::repo_root().join("Content/IndependentResources/base_v1").to_string_lossy().into_owned()); }
        let names = std::env::var("OK_OPEN_NAMES").unwrap_or_else(|_| "C009,C001,C049,C020".into());
        for name in names.split(',') {
            let card = crate::repo_root().join(format!("Content/CharacterCards/CrowdAPNG/{name}.png")).to_string_lossy().into_owned();
            let start = std::time::Instant::now();
            let (game, path) = (std::ffi::CString::new("").unwrap(), std::ffi::CString::new(card).unwrap());
            let mut out: *mut crate::session::OkSession = std::ptr::null_mut();
            let mut err = vec![0i8; 2048];
            let status = unsafe { crate::ffi::session_open(game.as_ptr(), path.as_ptr(), 0, &mut out, err.as_mut_ptr(), err.len() as i32) };
            eprintln!("OPEN {name}: status {status} {:.2} s", start.elapsed().as_secs_f64());
            if !out.is_null() { drop(unsafe { Box::from_raw(out) }); }
        }
    }
}

#[cfg(test)]
mod open_dump_tests {
    /// Each named CrowdAPNG card opened without the open cache, its session's bytes (to_preview_bytes) written to
    /// OK_DUMP_DIR/<name>.bin: two builds' opens compared byte for byte.
    #[test]
    #[ignore]
    fn dump_card_opens() {
        std::env::set_var("OK_NOCACHE", "1");
        if std::env::var("OK_BUILTIN_RESOURCES").is_err() { std::env::set_var("OK_BUILTIN_RESOURCES", crate::repo_root().join("Content/IndependentResources/v1").to_string_lossy().into_owned()); }
        if std::env::var("OK_BASE_LIBRARY").is_err() { std::env::set_var("OK_BASE_LIBRARY", crate::repo_root().join("Content/IndependentResources/base_v1").to_string_lossy().into_owned()); }
        let dir = std::path::PathBuf::from(std::env::var("OK_DUMP_DIR").expect("OK_DUMP_DIR"));
        std::fs::create_dir_all(&dir).unwrap();
        for name in std::env::var("OK_OPEN_NAMES").unwrap_or_else(|_| "C009,C001,C049,C020".into()).split(',') {
            let card = crate::repo_root().join(format!("Content/CharacterCards/CrowdAPNG/{name}.png")).to_string_lossy().into_owned();
            let (game, path) = (std::ffi::CString::new("").unwrap(), std::ffi::CString::new(card).unwrap());
            let mut out: *mut crate::session::OkSession = std::ptr::null_mut();
            let mut err = vec![0i8; 2048];
            let status = unsafe { crate::ffi::session_open(game.as_ptr(), path.as_ptr(), 0, &mut out, err.as_mut_ptr(), err.len() as i32) };
            assert_eq!(status, 0, "{name}");
            let s = unsafe { Box::from_raw(out) };
            std::fs::write(dir.join(format!("{name}.bin")), s.to_preview_bytes().unwrap()).unwrap();
        }
    }
}

#[cfg(test)]
mod card_pack_completeness_tests {
    use super::*;

    /// A card being recorded must carry every answer its own strict open may not take from the base library.
    ///
    /// The library holds models that only third-party mods use; `shared-ignore` lists them in `models/.gitignore`
    /// and a strict open refuses them (`okstrict::library_model`), because another machine's library has other mods.
    /// While recording, those queries are answered by the library here, and before 2026-11-27 the answer was simply
    /// returned: the card never saw it, the conversion reported no gap, and the card then failed its own strict open
    /// with "the OK card has N unanswered question(s)". That is how a card wearing a mod whose bundle two archives
    /// ship (`abdata/chara/ztoki/ztoki_04_socks_00.unity3d`, Docs/MOD_CATALOG_SUPPORT_20261126.md §4) lost its socks.
    #[test]
    fn a_library_answer_is_copied_into_the_card_being_recorded() {
        let id = id_of(4242, 4242);
        let (query, args, value) = ("texture_gpu_named", b"ztoki_socks_00_00_t".to_vec(), b"the decoded texture".to_vec());
        let library = Store::in_memory([((id, query.to_owned(), args.clone()), crate::unity::SourceBytes::from(value.clone()))]);
        *library.pack.write().unwrap() = Some(Arc::new(Store::recording_in_memory()));

        assert_eq!(library.get_raw(&id, query, &args).as_deref(), Some(&value[..]), "the library answers while recording");

        let pack = library.pack.read().unwrap().clone().expect("the card pack");
        assert_eq!(pack.get_own(&id, query, &args).as_deref(), Some(&value[..]),
            "the recorded card must keep the answer: its strict open may not ask the library for this model");
    }
}

#[cfg(test)]
mod record_search {
    /// Which models of a library hold a record of one query whose arguments start with given bytes (diagnostic, read only):
    /// `OK_FIND_LIB=<library> OK_FIND_QUERY=skel:bone_implants OK_FIND_HEX=<args prefix hex> cargo test --release --lib
    /// find_records -- --ignored --nocapture`. Prints `FOUND <model id> <args hex>` per record.
    #[test]
    #[ignore = "reads a whole base library"]
    fn find_records() {
        use rayon::prelude::*;
        let (Ok(lib), Ok(query)) = (std::env::var("OK_FIND_LIB"), std::env::var("OK_FIND_QUERY")) else { return };
        let prefix = std::env::var("OK_FIND_HEX").unwrap_or_default();
        let lib = std::path::PathBuf::from(lib);
        let ids: Vec<super::Id> = std::fs::read_dir(lib.join("models")).unwrap().flatten().filter(|d| d.path().is_dir())
            .flat_map(|d| std::fs::read_dir(d.path()).unwrap().flatten())
            .filter_map(|f| f.path().file_stem().and_then(|s| s.to_str()).and_then(super::id_from_hex))
            // OK_FIND_MODEL=<id hex>: only that model.
            .filter(|id| std::env::var("OK_FIND_MODEL").map_or(true, |m| super::hex(id) == m)).collect();
        let found: Vec<String> = ids.par_iter().flat_map(|id| super::model_records(&lib, id).unwrap_or_default().into_iter()
            .filter(|(q, a)| q == &query && super::hex(a).starts_with(&prefix))
            .map(|(_, a)| format!("FOUND {} {}", super::hex(id), super::hex(&a))).collect::<Vec<_>>()).collect();
        eprintln!("FIND models={} records={}", ids.len(), found.len());
        for f in found { println!("{f}"); }
    }

    /// Every record of a library, sorted, one line each (diagnostic, read only): `R <model> <query> <args hex>
    /// <sha256 of the stored value>` per model record, and the observation index's records (gamefs::dump_lines).
    /// `OK_DUMP_LIB=<library> OK_DUMP_OUT=<file> cargo test --release --lib dump_library -- --ignored --nocapture`.
    /// Dumps taken before and after an operation, diffed, show what it added, changed or removed.
    #[test]
    #[ignore = "reads a whole base library"]
    fn dump_library() {
        use rayon::prelude::*;
        use sha2::Digest;
        let (Ok(lib), Ok(out)) = (std::env::var("OK_DUMP_LIB"), std::env::var("OK_DUMP_OUT")) else { return };
        let lib = std::path::PathBuf::from(lib);
        let ids: Vec<super::Id> = std::fs::read_dir(lib.join("models")).unwrap().flatten().filter(|d| d.path().is_dir())
            .flat_map(|d| std::fs::read_dir(d.path()).unwrap().flatten())
            .filter_map(|f| f.path().file_stem().and_then(|s| s.to_str()).and_then(super::id_from_hex)).collect();
        let mut lines: Vec<String> = ids.par_iter().flat_map(|id| {
            let path = super::model_file(&lib, id);
            let model = super::load_model(&path, false);
            let file = std::fs::File::open(&path).unwrap();
            model.entries.iter().map(|((q, a), loc)| {
                let raw = super::read_loc(&file, loc).unwrap_or_default();
                format!("R\t{}\t{q}\t{}\t{}", super::hex(id), super::hex(a), super::hex(&sha2::Sha256::digest(&raw)))
            }).collect::<Vec<_>>()
        }).collect();
        crate::gamefs::activate(crate::gamefs::Mode::Replay, &lib, &lib).unwrap();
        lines.extend(crate::gamefs::dump_lines());
        crate::gamefs::deactivate();
        lines.sort();
        eprintln!("DUMP models={} lines={}", ids.len(), lines.len());
        std::fs::write(out, lines.join("\n") + "\n").unwrap();
    }
}

#[cfg(test)]
mod refused_conversion_tests {
    use super::conversion_output_path;
    use std::path::Path;
    #[test]
    fn a_refused_conversion_does_not_write_to_the_asked_for_path() {
        let out = Path::new("X:/cards/c12.png");
        assert_eq!(conversion_output_path(out, true), out.to_path_buf(),
            "a conversion that passed its size rule writes where it was asked to");
        let refused = conversion_output_path(out, false);
        assert_ne!(refused, out.to_path_buf(),
            "a refused conversion must not leave a file at the asked-for path");
        assert!(!refused.to_string_lossy().ends_with(".png"),
            "and its name must not look like a card, or the next person opens it as one");
    }

    #[test]
    fn the_size_gate_says_it_cannot_judge_when_the_sources_are_missing() {
        use super::{check_ok_card_size_with_sources as judge, SizeVerdict};
        assert!(matches!(judge(1000, 900, 1, 100, 0), SizeVerdict::Pass(_)),
            "complete sources and a card inside the limit must pass");
        assert!(matches!(judge(1000, 2000, 1, 100, 0), SizeVerdict::TooBig(_)),
            "complete sources and a card over the limit must fail");
        // **The same oversized card, but a zipmod it names is missing**: the denominator is not the material
        // it was made from, so there is no verdict to give.
        let unevaluated = judge(1000, 2000, 1, 100, 3);
        assert!(matches!(unevaluated, SizeVerdict::Unevaluated(_)),
            "a missing source must give no verdict, neither pass nor fail");
        assert!(!unevaluated.is_too_big(),
            "and it must not count as a failure: that blames the card for this machine's mod folder");
        assert!(unevaluated.message().contains("3 zipmod"),
            "and it must say how many are missing, or nobody can act on it");
    }
}

#[cfg(test)]
mod discover_installation_tests {
    use std::fs;

    /// **A folder is an installation only when it has bdata.** This checkout has UserData/ and mods/ and no
    /// bdata, and the first rule (`abdata` OR (`UserData` AND `mods`)) answered a card kept in `ref/png/`
    /// with the checkout itself. The reader writes what it is told into the settings, so every card opened after that
    /// one looked for its zipmods in a tree with none: 拾光 came out of the fresh package with the same 26 parts and
    /// the default hair that the fix was written to cure (2026-12-17). Making `is_game` accept
    /// `UserData` + `mods` again turns this test red.
    #[test]
    fn a_tree_with_userdata_and_mods_but_no_abdata_is_not_an_installation() {
        let tmp = std::env::temp_dir().join(format!("ok-discover-{}", std::process::id()));
        let checkout = tmp.join("checkout");
        let game = tmp.join("game");
        for d in [checkout.join("UserData"), checkout.join("mods"), checkout.join("ref/png"),
                  game.join("abdata"), game.join("UserData"), game.join("mods")] {
            fs::create_dir_all(&d).expect("the test tree");
        }
        let card_in_checkout = checkout.join("ref/png/card.png");
        let card_in_game = game.join("UserData/chara/female/card.png");
        fs::create_dir_all(card_in_game.parent().unwrap()).expect("the card folder");
        for f in [&card_in_checkout, &card_in_game] { fs::write(f, b"not a real png").expect("the card"); }

        // The library is given as a path that holds no index, so only the card's own ancestors can answer: an
        // installation is found or nothing is.
        let no_lib = tmp.join("no-library");
        assert_eq!(super::discover_installation(Some(&card_in_checkout), &no_lib, None), None,
            "a checkout with UserData/ and mods/ but no abdata/ must not pass as a game");
        let found = super::discover_installation(Some(&card_in_game), &no_lib, None);
        assert_eq!(found.as_ref().map(|(p, how)| (p.as_path(), *how)), Some((game.as_path(), "the card's own folder")),
            "a card inside a real installation is answered with it");

        let _ = fs::remove_dir_all(&tmp);
    }

    /// **A folder the settings already hold is searched past when it is not an installation.** Writing the answer into
    /// the settings is what makes a wrong one permanent, so the wrong one has to be recognised on the next open: the
    /// settings held `E:/OpenKoikatsu` for every card after 拾光 (2026-12-17). The same path also covers the game
    /// being moved -- the old folder stops being an installation, so the search runs again. A folder that **is** one
    /// is left alone, or every open would hunt for a game it already has.
    #[test]
    fn a_configured_folder_that_is_not_an_installation_is_searched_past() {
        let tmp = std::env::temp_dir().join(format!("ok-discover-set-{}", std::process::id()));
        let not_a_game = tmp.join("checkout");
        let game = tmp.join("game");
        for d in [not_a_game.join("UserData"), not_a_game.join("mods"), game.join("abdata"), game.join("UserData")] {
            fs::create_dir_all(&d).expect("the test tree");
        }
        let card = game.join("UserData/chara/female/card.png");
        fs::create_dir_all(card.parent().unwrap()).expect("the card folder");
        fs::write(&card, b"not a real png").expect("the card");
        let no_lib = tmp.join("no-library");

        // Set to the checkout: not an installation, so the search runs and the card's own game replaces it.
        let found = super::discover_installation(Some(&card), &no_lib, Some(&not_a_game));
        assert_eq!(found.as_ref().map(|(p, _)| p.as_path()), Some(game.as_path()),
            "a configured folder with no abdata/ must be searched past");
        // Set to the game itself: there is nothing to find, and the open must not be told to change anything.
        assert_eq!(super::discover_installation(Some(&card), &no_lib, Some(&game)), None,
            "a configured folder that is an installation is left alone");

        let _ = fs::remove_dir_all(&tmp);
    }
}

#[cfg(test)]
mod migration_view_tests {
    use crate::mods::MigrationEntry as M;
    use std::collections::HashSet;

    fn set(items: &[&str]) -> HashSet<String> { items.iter().map(|s| s.to_string()).collect() }

    /// **The view must hold the archive a migration will send a slot to, and nothing else -- and the question the
    /// card asks must not change.**
    ///
    /// The migration rewrites the GUID inside the open, long after the view is fixed, so without this the gate
    /// refuses the target's archive: the migration fires, the catalogue it then asks is empty, and the slot is
    /// reported missing anyway (2026-12-17, `nashi.SkirtWithPetticoat_djeeta:5199471 -> …:792` followed by
    /// `refused to open [nashi]Skirt v4.1.zipmod`). The targets come back **on their own**, because the set of GUIDs
    /// a card names is a question an OK card records: the first try put them in that set and every OK card naming a
    /// mod stopped opening with `okLt guids (…, never asked: …)`, exactly as the uncensor GUIDs did on 2026-11-19.
    #[test]
    fn the_targets_come_back_on_their_own_and_only_the_targets() {
        let entry = |new: &str| M { kind: "Migrate".into(), guid_old: "old.one".into(), guid_new: new.into(),
            category: 106, id_old: 5199471, id_new: 792 };
        let wanted = set(&["old.one", "other.mod"]);
        let targets = |f: &dyn Fn(&str) -> Vec<M>| -> Vec<String> {
            super::migration_targets(&wanted, f).into_iter().collect()
        };
        // ① Only the target comes back -- never the card's own GUIDs, which must keep their question intact.
        assert_eq!(targets(&|g: &str| if g == "old.one" { vec![entry("new.one")] } else { Vec::new() }),
            vec!["new.one".to_string()]);
        // ② **The negative the whole change hangs on**: nothing migrated, nothing added at all.
        assert!(targets(&|_: &str| Vec::new()).is_empty(), "no migration entries: nothing is added");
        // ③ An empty `guidNew` is not a target (78 of this installation's entries are of that shape).
        assert!(targets(&|_: &str| vec![entry("")]).is_empty());
        assert!(targets(&|_: &str| vec![entry("   ")]).is_empty(), "nor whitespace");
        // ④ Several entries for one GUID bring all their targets, once each, in a fixed order.
        assert_eq!(targets(&|_: &str| vec![entry("b.mod"), entry("a.mod"), entry("a.mod")]),
            vec!["a.mod".to_string(), "b.mod".to_string()]);
        // ⑤ A target the card already names is not added again: its archive is already in the view.
        assert!(super::migration_targets(&set(&["old.one", "new.one"]), |_| vec![entry("new.one")]).is_empty());
    }

    // The gate half of this -- that an archive outside the view is refused and one inside it opens -- lives in
    // `gamefs::open_gate_tests::a_migration_target_is_visible_only_when_the_view_holds_it`, where the gate is visible.
}

#[cfg(test)]
mod narrow_view_tests {
    /// **An original card never widens its view to the whole mods tree.**
    ///
    /// A card naming an UncensorSelector body nothing installed declares used to make `with_zipmods_view` call
    /// `set_narrow_mods(None)`, and everything downstream then read every zipmod of the installation one at a time:
    /// `SPOT open_zip` 14,926 instead of 500, and 169.5 seconds on the user's machine for a single card, of which
    /// about 6 were CPU -- the rest was waiting on file opens (2026-12-17, Docs/ERROR_LOG.md). The body the card
    /// got out of that walk was the default one anyway, because the original's `BodyDictionary` is a case-sensitive
    /// `Dictionary` and `bp.profundis` is not `BP.profundis`.
    ///
    /// What replaced it is a lookup, not a walk: the archive that declares the part joins the view, and a part
    /// nothing declares leaves the default body standing. The property that has to hold is **the absence of the
    /// retreat**, and the compiler cannot see an absence -- so it is scanned for, the way
    /// `modsindex::the_cli_route_and_the_in_process_route_share_one_body` scans. Comments are stripped first, or
    /// this very paragraph (which names the call) would be read as the thing it forbids. Denominators first: a scan
    /// that found nothing must not pass as green.
    ///
    /// Putting `crate::gamefs::set_narrow_mods(None)` back inside `with_zipmods_view` makes this test fail.
    #[test]
    fn with_zipmods_view_never_gives_up_the_narrow_view() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/oklib.rs");
        let text = std::fs::read_to_string(&path).expect("oklib.rs");
        let code: String = text.lines().map(|l| match l.find("//") { Some(i) => &l[..i], None => l })
            .collect::<Vec<_>>().join("\n");
        assert!(code.len() > 100_000, "the scan read the file: {} bytes of code", code.len());
        let body = code.split("fn with_zipmods_view").nth(1).expect("with_zipmods_view is still there");
        let body = &body[..body.find("\nfn set_view_pack_ids").unwrap_or(body.len())];
        assert!(body.contains("NarrowMods::new"), "the scan found the body that builds the view: {} bytes", body.len());
        assert!(body.contains("uncensor_archives_for_guid"),
            "a part the view lacks is fetched by asking the index which archive declares it");
        // `set_narrow_mods(None)` legitimately appears **once**, in NarrowGuard's Drop, which is what puts the view
        // away when the open ends. Any second one is the retreat. Counting beats a plain `contains`, which would
        // have to be green with the guard there and so could never be red at all.
        let lines: Vec<&str> = body.lines().filter(|l| l.contains("set_narrow_mods(None)")).collect();
        assert_eq!(lines.len(), 1, "exactly one set_narrow_mods(None) belongs here -- NarrowGuard's Drop, which \
             puts the view away when the open ends. More than one means the whole-tree retreat is back, and one \
             card then opens every archive of the installation (14,926 opens, 169.5 s): {lines:?}");
        assert!(lines[0].contains("impl Drop for NarrowGuard"),
            "the one that is left must be the guard's, not a retreat written in the guard's place: {:?}", lines[0]);
    }

    /// **What the source scan above cannot see: whether an open really leaves the other archives alone.**
    ///
    /// The scan only knows the retreat is gone. It stayed green while the uncensor question was asked *before* the
    /// view went up -- and that question lists `mods/` and opens every archive the index does not know, which on a
    /// player's machine (whose mods our index was never built from) is the whole-tree walk again (caught in review,
    /// 2026-12-17). Only an open can show that.
    ///
    /// A fake installation: an empty `abdata`, the game's exe, and `mods/decoys/` with 300 small archives that carry
    /// a valid manifest and a GUID nothing has ever heard of -- what a stranger's mods folder looks like to our
    /// index. The card is a real original card naming an UncensorSelector body nothing declares (`bp.profundis`),
    /// which is exactly the card that took 169.5 seconds. `mods/elsewhere/` holds one archive the card really names,
    /// **under a folder name this machine's index does not know**, to show that finding it costs a listing and not a
    /// read of everything else.
    ///
    /// Asserted: the 300 decoys are **opened zero times** (`watched_real_opens`, which counts opens and not the
    /// asking -- `watched_accesses` would count a refusal too), and the card still opens with parts.
    ///
    /// Reverse test: move the uncensor question back above `set_narrow_mods`, or take the `open_zip` gate out, and
    /// the count stops being zero.
    ///
    /// Ignored: it needs this machine's base library and one real card.
    ///   cargo test --release --lib -- --ignored --nocapture an_open_never_reads_archives_the_card_did_not_name
    #[test]
    #[ignore = "reads the local base library and one original card"]
    fn an_open_never_reads_archives_the_card_did_not_name() {
        use std::io::Write;
        let lib = std::env::var("OK_BASE_LIBRARY").map(std::path::PathBuf::from)
            .unwrap_or_else(|_| crate::repo_root().join("Content/IndependentResources/base_v1"));
        assert!(lib.join("mods_index.db").is_file(), "needs a built library at {}", lib.display());
        let card = std::env::var("OK_ORIGINAL_CARD").map(std::path::PathBuf::from).unwrap_or_else(|_|
            std::path::PathBuf::from("D:/KoikatuSunshinezz/UserData/chara/female/弹丸论破 - 索尼娅 内瓦曼2.png"));
        assert!(card.is_file(), "needs the original card at {}", card.display());
        std::env::set_var("OK_NOCACHE", "1");

        let root = std::env::temp_dir().join(format!("ok-narrow-open-{}", std::process::id()));
        let decoys = root.join("mods/decoys");
        std::fs::create_dir_all(&decoys).unwrap();
        std::fs::create_dir_all(root.join("abdata")).unwrap();
        std::fs::write(root.join("KoikatsuSunshine.exe"), b"").unwrap();
        for i in 0..300 {
            let mut zip = zip::ZipWriter::new(std::fs::File::create(decoys.join(format!("decoy{i:03}.zipmod"))).unwrap());
            zip.start_file("manifest.xml", zip::write::SimpleFileOptions::default()).unwrap();
            write!(zip, "<?xml version=\"1.0\" encoding=\"utf-8\"?><manifest schema-ver=\"1\">\
                <guid>ok.test.decoy.{i:03}</guid><name>decoy {i}</name><version>1.0</version><game>Koikatsu Sunshine</game></manifest>").unwrap();
            zip.finish().unwrap();
        }
        let before = std::fs::read_dir(&decoys).unwrap().count();
        assert_eq!(before, 300, "the decoys were written, so a zero below is not an empty folder");
        let bare;

        crate::gamefs::watch_root(Some(&decoys));
        let opened = super::open_with_zipmods(&lib, &root, &card, 0);
        let reads = crate::gamefs::watched_real_opens();
        crate::gamefs::watch_root(None);
        std::fs::remove_dir_all(&root).ok();

        let session = opened.unwrap_or_else(|e| panic!("the card must still open on an installation that has none \
            of its mods -- missing parts are missing parts, not a refusal: {e}"));
        assert!(!session.parts.is_empty(), "and it must have parts to draw");
        assert_eq!(reads, 0, "an open read {reads} of the 300 archives the card never named. The view must be up \
            before anything asks about mods, and open_zip must refuse what the view does not show.");
        bare = session.parts.len();

        // **Somebody else's machine keeps the same mod in another folder.** The index records where it is on THIS
        // machine, which is no help there -- but the file name is, so one of the card's real mods is put under a
        // folder name the index has never seen. It has to be found and worn (more parts than without it), and the
        // 300 strangers have to stay at zero: a name is matched against a listing, not hunted for by opening things.
        let mods_dir = std::path::PathBuf::from(std::env::var("OK_GAME_MODS")
            .unwrap_or_else(|_| "D:/KoikatuSunshinezz/mods".to_owned()));
        let wanted = "[Creamstar] Mordhau Outfits v6.1.zipmod";
        let Some(real) = crate::mods::all_zipmods(&mods_dir).into_iter()
            .find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(wanted))) else {
                eprintln!("skipping the moved-mod half: {wanted} is not under {} (OK_GAME_MODS)", mods_dir.display());
                std::fs::remove_dir_all(&root).ok();
                return;
            };
        std::fs::create_dir_all(root.join("mods/somewhere_else_entirely")).unwrap();
        std::fs::copy(&real, root.join("mods/somewhere_else_entirely").join(wanted)).unwrap();

        crate::gamefs::watch_root(Some(&decoys));
        let opened = super::open_with_zipmods(&lib, &root, &card, 0);
        let reads = crate::gamefs::watched_real_opens();
        crate::gamefs::watch_root(None);
        std::fs::remove_dir_all(&root).ok();
        let session = opened.expect("the card opens with the moved mod too");
        assert_eq!(reads, 0, "finding a mod by name read {reads} of the 300 unrelated archives: the listing must \
            decide which to open, not a hunt through the tree");
        assert!(session.parts.len() > bare, "the mod moved to another folder was not found: {} parts with it, {bare} \
            without. The index gives its file name; the tree's listing gives where that name is.", session.parts.len());
    }

    /// **The second card of a process is read like the first.** The reader is one process that keeps changing cards,
    /// so anything a card leaves behind -- a memoized "there is none", a view, a mounted installation -- is served to
    /// the next one, and a test that opens a single card cannot see it. On 2026-12-17 the same card came out with 42
    /// parts and then 25 with the default hair, and a card whose uncensor body is installed came out with the default
    /// body after a card of the other game had been opened.
    ///
    /// Reverse test: put `crate::modsindex::uncensor_manifests`'s None back into its memo, or take `effective_tree`
    /// out of `guid_archive`, and the second and third readings below stop matching the first.
    #[test]
    #[ignore = "needs the installation and its base libraries"]
    fn a_card_opens_the_same_way_whatever_was_opened_before_it() {
        let Some(active) = super::configured_library() else { eprintln!("no base library configured"); return; };
        let (Some(kk1), Some(kks)) = (super::library_for_card_game(&active, "kk"), super::library_for_card_game(&active, "kks"))
            else { eprintln!("both base libraries are needed"); return; };
        let game = std::path::PathBuf::from(std::env::var("OK_GAME_ROOT").unwrap_or_else(|_| "D:/KoikatuSunshinezz".into()));
        let a = std::path::PathBuf::from("E:/OpenKoikatsu/ref/png/拾光.png");
        let b = game.join("UserData/chara/female/弹丸论破 - 索尼娅 内瓦曼2.png");
        if !a.is_file() || !b.is_file() { eprintln!("the two cards are not on this machine"); return; }
        // Each reading: how many parts were drawn, and whether her own uncensor body went on. Through
        // `open_original_card`, the entry the reader and the CLI use -- it is the one that picks the card's library
        // and mounts the installation, and those are what the previous card leaves behind. Opening with
        // `open_with_zipmods` directly does not reproduce it: a test of the inner call stayed green through both
        // halves of this bug.
        let _ = (&kk1, &kks);
        let read = |card: &std::path::Path| {
            let mut s = super::open_original_card(&game, card, 0).expect("an original card").expect("the card opens");
            // The same steps the walk takes after the open (`--oklib hair-check`), because they are part of what one
            // card leaves to the next.
            let bytes = std::fs::read(card).unwrap();
            crate::portable::hairdeck::apply_card(&mut s, card, &bytes).ok();
            let hair = crate::portable::hairdeck::visible_hair_parts(&s).len();
            let reading = (s.parts.len(), hair, super::card_body_replaced());
            eprintln!("read {}: parts={} hair={} body_replaced={}", card.display(), reading.0, reading.1, reading.2);
            reading
        };
        let first_a = read(&a);
        let first_b = read(&b);
        // A, B, A, B, A in one process -- the order that broke it.
        for round in 0..2 {
            assert_eq!(read(&a), first_a, "round {round}: the Koikatsu 1 card was read differently after the \
                Sunshine card -- something the other open left behind is being served to it");
            assert_eq!(read(&b), first_b, "round {round}: the Sunshine card was read differently after the \
                Koikatsu 1 card");
        }
        // And three times in a row with nothing in between.
        assert_eq!(read(&a), first_a, "the same card read a third time in a row came out differently");
    }
}

/// The son gate is an input of the open, so it has to be in the open cache's key: without it a Studio add and a
/// reader open of the same card share one entry, and whichever opened first decides what the other gets, silently
/// (2026-12-16). Bumping SESSION_CACHE_REVISION only retires old entries; this is what keeps the two apart.
#[test]
fn the_open_cache_key_tells_a_studio_add_from_any_other_open() {
    let dir = std::env::temp_dir().join(format!("ok-son-gate-key-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let card = dir.join("card.png");
    std::fs::write(&card, b"not a real card, only bytes to hash").unwrap();
    let plain = session_cache_key(&dir, &card, 0).expect("a key");
    assert_eq!(session_cache_key(&dir, &card, 0).as_deref(), Some(plain.as_str()), "the key is not stable");
    let studio = { let _g = crate::card::SonGateStudio::begin(true); session_cache_key(&dir, &card, 0).expect("a key") };
    assert_ne!(plain, studio, "a Studio add and a reader open share one cache entry");
    // And the guard put it back: the next plain open finds the plain entry.
    assert_eq!(session_cache_key(&dir, &card, 0).as_deref(), Some(plain.as_str()));
    let _ = std::fs::remove_dir_all(&dir);
}
