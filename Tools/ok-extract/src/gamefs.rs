//! Game file gateway for the OK base library.
//!
//! Character generation observes the installation through these functions:
//! file reads, directory listings, existence checks, metadata and zipmod
//! entries. Outside a library session they are the std operations.
//!
//! Recording (`Record`): the real installation is read and every observation
//! under the game root is logged. Unity bundles are logged only by content id;
//! their data lives in the library as OK models (oklib queries). Other files
//! (configs, mod manifests, list CSVs, loose sideloader PNGs) are kept as data.
//!
//! Replay (`Replay`): the game root is the library directory; every
//! observation is answered from the log, Unity bundles as in-memory model
//! handles. Nothing of the installation is needed for shared resources.
//!
//! Fallback (replay only, opt-in when opening an original KKS card): zipmods the
//! library does not hold (card-specific mods, entries of a recorded zipmod that
//! were never converted) are read from real directories: the card's directory
//! (loose `.zipmod`s there count as `mods/`) and the zipmods of the game's `mods/`
//! that the card names by GUID. Only `mods/` is served: vanilla data always comes
//! from the library, so an original card needs the library plus its own zipmods.
use std::collections::BTreeMap;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode { Record, Replay }

#[derive(Clone, Debug, serde::Deserialize)]
pub enum Entry {
    Missing,
    Dir,
    /// Exists (a plugin, an unread file); content never observed.
    Present(u64),
    Data(Vec<u8>),
    Model(crate::oklib::Id, u64),
    /// A replayed library's `Data` left in its mapped index (offset, length): the index's file contents are about a
    /// GB that every library session used to hold in memory. Written as `Data`, never read back as this.
    #[serde(skip_deserializing)]
    Mapped(usize, usize),
    /// An OK card pack's `Data` left in the pack's decompressed bytes (an open used to copy them all out). Written as
    /// `Data`, never read back as this; copied out (`portable`) when kept beyond the open.
    #[serde(skip_deserializing)]
    Shared(PackData),
}

/// Bytes of a mounted card pack (`Entry::Shared`).
#[derive(Clone)]
pub struct PackData(crate::unity::SourceBytes);
impl std::fmt::Debug for PackData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "PackData({} bytes)", self.0.len()) }
}

impl serde::Serialize for Entry {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeTupleVariant;
        match self {
            Entry::Missing => s.serialize_unit_variant("Entry", 0, "Missing"),
            Entry::Dir => s.serialize_unit_variant("Entry", 1, "Dir"),
            Entry::Present(len) => s.serialize_newtype_variant("Entry", 2, "Present", len),
            Entry::Data(bytes) => s.serialize_newtype_variant("Entry", 3, "Data", bytes),
            Entry::Model(id, len) => {
                let mut t = s.serialize_tuple_variant("Entry", 4, "Model", 2)?;
                t.serialize_field(id)?;
                t.serialize_field(len)?;
                t.end()
            }
            Entry::Mapped(..) => s.serialize_newtype_variant("Entry", 3, "Data", &self.data().unwrap_or_default()),
            Entry::Shared(bytes) => s.serialize_newtype_variant("Entry", 3, "Data", &*bytes.0),
        }
    }
}

impl Entry {
    /// Recorded file content (`Data`, or `Data` left in the mapped index).
    fn data(&self) -> Option<Vec<u8>> {
        match self {
            Entry::Data(bytes) => Some(bytes.clone()),
            Entry::Mapped(offset, len) => {
                #[cfg(test)] if let Some(map) = TEST_INDEX_MAP.with(|m| m.borrow().clone()) { return map.get(*offset..*offset + *len).map(<[u8]>::to_vec); }
                INDEX_MAP.read().unwrap().as_ref().and_then(|m| m.get(*offset..*offset + *len)).map(<[u8]>::to_vec)
            }
            Entry::Shared(bytes) => Some(bytes.0.to_vec()),
            _ => None,
        }
    }
    fn is_data(&self) -> bool { matches!(self, Entry::Data(_) | Entry::Mapped(..) | Entry::Shared(_)) }
    fn data_len(&self) -> Option<usize> {
        match self { Entry::Data(bytes) => Some(bytes.len()), Entry::Mapped(_, len) => Some(*len), Entry::Shared(bytes) => Some(bytes.0.len()), _ => None }
    }
}

/// The decompressed index of the replayed library, mapped (`Entry::Mapped` points into it).
static INDEX_MAP: RwLock<Option<Arc<memmap2::Mmap>>> = RwLock::new(None);
// A test's own index, on its thread: the process's is the library every other test reads through (one swapped and
// cleared it, and the running tests' cards lost their library entries as gaps of their strict opens, 2026-11-05).
#[cfg(test)] thread_local! { static TEST_INDEX_MAP: std::cell::RefCell<Option<Arc<memmap2::Mmap>>> = const { std::cell::RefCell::new(None) }; }

/// Borrowed twins of the index types: the index deserialized in place from its mapped bytes.
#[derive(serde::Deserialize)]
enum EntryRef<'a> { Missing, Dir, Present(u64), Data(#[serde(borrow)] &'a [u8]), Model(crate::oklib::Id, u64) }
#[derive(serde::Deserialize)]
struct ZipIndexRef<'a> { names: Vec<(String, u64, u32, bool)>, #[serde(borrow)] entries: BTreeMap<usize, EntryRef<'a>> }
#[derive(serde::Deserialize)]
pub(crate) struct IndexRef<'a> {
    #[serde(borrow)] files: BTreeMap<String, EntryRef<'a>>,
    dirs: BTreeMap<String, Vec<(String, bool)>>,
    #[serde(borrow)] zips: BTreeMap<String, ZipIndexRef<'a>>,
}

/// A card pack's index read in place from its decompressed bytes `raw`: file contents stay there (`Entry::Shared`).
pub(crate) fn pack_index(parsed: IndexRef<'_>, raw: &crate::unity::SourceBytes) -> Index {
    let base = raw.as_ptr() as usize;
    let entry = |e: EntryRef| match e {
        EntryRef::Missing => Entry::Missing,
        EntryRef::Dir => Entry::Dir,
        EntryRef::Present(len) => Entry::Present(len),
        EntryRef::Data(bytes) => Entry::Shared(PackData(raw.sub(bytes.as_ptr() as usize - base, bytes.len()))),
        EntryRef::Model(id, len) => Entry::Model(id, len),
    };
    Index {
        files: parsed.files.into_iter().map(|(k, e)| (k, entry(e))).collect(),
        dirs: parsed.dirs,
        zips: parsed.zips.into_iter().map(|(k, z)| (k, ZipIndex { names: z.names, entries: z.entries.into_iter().map(|(i, e)| (i, entry(e))).collect() })).collect(),
    }
}

/// A replayed library's index from a mapped, decompressed copy kept in the library's work area (made once per index
/// file, written through a map). None when that copy cannot be made or read: the index is then loaded whole.
fn mapped_index(library: &Path) -> Option<(Index, Arc<memmap2::Mmap>)> {
    let source = index_path(library);
    let meta = std::fs::metadata(&source).ok()?;
    let stamp = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    let dir = library.join("work").join("index-cache");
    let cache = dir.join(format!("{}-{stamp}.raw", meta.len()));
    let compressed_file = std::fs::File::open(&source).ok()?;
    let compressed = unsafe { memmap2::Mmap::map(&compressed_file) }.ok()?;
    let raw_len = u32::from_le_bytes(compressed.get(..4)?.try_into().ok()?) as u64;
    if std::fs::metadata(&cache).map(|m| m.len()).ok() != Some(raw_len) {
        std::fs::create_dir_all(&dir).ok()?;
        let tmp = dir.join(format!("{}.{}.tmp", cache.file_name()?.to_string_lossy(), std::process::id()));
        let file = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(true).open(&tmp).ok()?;
        file.set_len(raw_len).ok()?;
        let mut out = unsafe { memmap2::MmapMut::map_mut(&file) }.ok()?;
        let written = lz4_flex::block::decompress_into(&compressed[4..], &mut out[..]).ok();
        let flushed = out.flush().is_ok();
        drop(out);
        drop(file);
        if written != Some(raw_len as usize) || !flushed { let _ = std::fs::remove_file(&tmp); return None; }
        if std::fs::rename(&tmp, &cache).is_err() { let _ = std::fs::remove_file(&tmp); }
        // Earlier copies belong to replaced index files.
        for old in std::fs::read_dir(&dir).ok()?.flatten() {
            if old.path() != cache && old.path().extension().is_some_and(|e| e == "raw") { let _ = std::fs::remove_file(old.path()); }
        }
    }
    drop(compressed);
    let file = std::fs::File::open(&cache).ok()?;
    let map = Arc::new(unsafe { memmap2::Mmap::map(&file) }.ok()?);
    if map.len() as u64 != raw_len { return None; }
    let parsed: IndexRef = bincode::deserialize(&map[..]).ok()?;
    let base = map.as_ptr() as usize;
    let entry = |e: EntryRef| match e {
        EntryRef::Missing => Entry::Missing,
        EntryRef::Dir => Entry::Dir,
        EntryRef::Present(len) => Entry::Present(len),
        EntryRef::Data(bytes) => Entry::Mapped(bytes.as_ptr() as usize - base, bytes.len()),
        EntryRef::Model(id, len) => Entry::Model(id, len),
    };
    let index = Index {
        files: parsed.files.into_iter().map(|(k, e)| (k, entry(e))).collect(),
        dirs: parsed.dirs,
        zips: parsed.zips.into_iter().map(|(k, z)| (k, ZipIndex { names: z.names, entries: z.entries.into_iter().map(|(i, e)| (i, entry(e))).collect() })).collect(),
    };
    Some((index, map))
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct ZipIndex {
    /// (name, uncompressed size, crc32, is_dir) per archive index.
    pub names: Vec<(String, u64, u32, bool)>,
    pub entries: BTreeMap<usize, Entry>,
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Index {
    pub files: BTreeMap<String, Entry>,
    pub dirs: BTreeMap<String, Vec<(String, bool)>>,
    pub zips: BTreeMap<String, ZipIndex>,
}

struct State {
    mode: Mode,
    root: String,
    index: Mutex<Index>,
    dirty: std::sync::atomic::AtomicBool,
}

static STATE: RwLock<Option<Arc<State>>> = RwLock::new(None);

/// A real directory consulted in replay for what the library lacks.
#[derive(Clone, Debug)]
pub struct Fallback {
    /// A directory whose `mods/` is consulted (empty: none).
    pub root: PathBuf,
    /// The card's directory: `mods/<path>` also resolves to `<root>/<file name>`.
    pub loose_mods: bool,
    /// Single archives exposed as `mods/<file name>` (the zipmods a card names by GUID).
    pub files: Vec<PathBuf>,
    /// `root` is the game installation: its whole `mods/` answers only what the library cannot (a recorded
    /// zipmod whose model is not in this checkout), the library's own models keep precedence, and nothing it
    /// serves is taken into a card being recorded (the recording finds such zipmods through its gaps instead).
    pub installation: bool,
    /// The installation's settings (shadow ramp, UncensorSelector configuration) are read from `root` too. Not when
    /// only a zipmod folder was given: those come from the shared resources (the library, the project's Config).
    pub settings: bool,
}
static FALLBACK: RwLock<Vec<Fallback>> = RwLock::new(Vec::new());
fn fallback_roots() -> Option<std::sync::RwLockReadGuard<'static, Vec<Fallback>>> {
    if not_this_opens() { None } else { Some(FALLBACK.read().unwrap()) }
}
/// Whether the fallback and the narrow view that are up now (process-wide, the original card's that is opening) are
/// another's than this thread's: it works for no open, or for an OK card's, which reads her own pack and the library only.
/// Under the other's view her pack's archives were refused: C000 opened beside an original card had 18 of her 33 parts,
/// every time (2026-12-23, `an_ok_card_beside_an_original_card_is_the_one_alone`).
fn not_this_opens() -> bool {
    (crate::oklib::is_outside_opens() && !crate::oklib::sees_fallback()) || crate::oklib::opens_from_its_own()
}
/// Whether a fallback is set (an original card open with its zipmods, see `oklib::pack_parallel`).
pub fn fallback_active() -> bool { !FALLBACK.read().unwrap().is_empty() }

/// Game settings files (logical keys) read from the installation when one is given (see `read`).
///
/// **Reading one more of this machine's settings means adding it here in the same change.** This list is what
/// an OK card carries with it; a setting read but left out of it makes a card that looks one way on the
/// machine it was converted on and another way everywhere else, and that breaks the one promise an OK card
/// makes -- it opens from itself. A card that renders differently per machine is worse than a setting we never
/// read, because nothing announces it (2026-12-12, while weighing whether to follow KSOX's `Texture size
/// limit`: the setting decides the composite canvas, so its absence here would silently halve or double a
/// card's face texture elsewhere).
const INSTALLATION_SETTINGS: &[&str] = &["userdata/config/system.xml", "bepinex/config/com.deathweasel.bepinex.uncensorselector.cfg",
    // KSOX's `Texture size limit` decides the overlay composite's canvas (`clothes_texture::overlay_canvas`),
    // so a card converted where it is `OriginalX2` has to open at that size anywhere.
    "bepinex/config/ksox.cfg"];

/// The game installation exposed by the current fallback, if any.
pub fn fallback_installation() -> Option<PathBuf> {
    fallback_roots()?.iter().find(|f| f.installation && f.settings && !f.root.as_os_str().is_empty()).map(|f| f.root.clone())
}
/// The installation whose settings this open follows (shadow ramp, UncensorSelector, KKS_Colliders, KSOX): none for a card
/// that says what its settings were (`card_settings`), as there is none for an OK card. A new reader of a setting asks here.
pub fn settings_installation() -> Option<PathBuf> { if card_settings().is_some() { None } else { fallback_installation() } }
/// The settings the card being opened says it was opened with (`oklib::working_card`): logical key -> contents. What is not
/// in it was not recorded either, and gets the shared resources' answer. Process-wide like the fallback, put up beside it.
pub type CardSettings = std::collections::BTreeMap<String, Vec<u8>>;
static CARD_SETTINGS: RwLock<Option<Arc<CardSettings>>> = RwLock::new(None);
pub fn set_card_settings(settings: Option<CardSettings>) { *CARD_SETTINGS.write().unwrap() = settings.map(Arc::new); }
pub fn card_settings() -> Option<Arc<CardSettings>> { if not_this_opens() { None } else { CARD_SETTINGS.read().unwrap().clone() } }
/// Those of a pack.
pub(crate) fn settings_of(index: &Index) -> CardSettings {
    INSTALLATION_SETTINGS.iter().filter_map(|k| Some((k.to_string(), index.files.get(*k).and_then(entry_bytes)?))).collect()
}
/// The game installation mounted as the current fallback, whether or not its settings are read: a Koikatsu 1 card
/// opened beside a Sunshine installation mounts it for its mods only (`settings: false`), and it is still the place
/// a Sunshine shader can come from (`clothes_texture::kks_installation_create_shader`).
pub fn fallback_installation_root() -> Option<PathBuf> {
    fallback_roots()?.iter().find(|f| f.installation && !f.root.as_os_str().is_empty()).map(|f| f.root.clone())
}
/// The card directory exposed by the current fallback, if any.
pub fn fallback_card_dir() -> Option<PathBuf> {
    fallback_roots()?.iter().find(|f| f.loose_mods && !f.root.as_os_str().is_empty()).map(|f| f.root.clone())
}
/// The bytes the replayed OK card's pack holds for `path` (not the library's).
pub fn overlay_bytes(path: &Path) -> Option<Vec<u8>> {
    let st = state()?;
    let key = logical(&st, path)?;
    if let Some(bytes) = card_settings().and_then(|s| s.get(&key).cloned()) { return Some(bytes); }
    replay_overlay()?.index.lock().unwrap().files.get(&key).and_then(entry_bytes)
}
/// Takes `bytes` as `path`'s content into the card being recorded (no effect otherwise).
pub fn record_overlay_bytes(path: &Path, bytes: &[u8]) {
    let Some(st) = state() else { return };
    let Some(key) = logical(&st, path) else { return };
    overlay_file(&key, Entry::Data(bytes.to_vec()));
}

/// Card-specific observations layered over the library index (replay only), consulted first.
/// Recording: what the zipmod fallback serves while an original card becomes an OK card.
/// Replaying: the pack an OK card carries (`okLc`), so it opens from OK data alone.
pub struct Overlay { record: bool, index: Mutex<Index> }
static OVERLAY: RwLock<Option<Arc<Overlay>>> = RwLock::new(None);

/// Sets (or clears) the overlay; `record` collects fallback observations into it.
pub fn set_overlay(index: Option<Index>, record: bool) {
    FALLBACK_GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    *OVERLAY.write().unwrap() = index.map(|index| Arc::new(Overlay { record, index: Mutex::new(index) }));
}
/// Removes the overlay and returns its observations.
pub fn take_overlay() -> Option<Index> {
    let o = OVERLAY.write().unwrap().take()?;
    let index = std::mem::take(&mut *o.index.lock().unwrap());
    Some(index)
}
/// The process-wide overlay (the one being recorded while an original card is converted).
pub fn process_overlay() -> Option<Arc<Overlay>> { OVERLAY.read().unwrap().clone() }
/// A replaying overlay over `index`, for one open's pack (oklib::PackScope).
pub fn replay_overlay_of(index: Index) -> Arc<Overlay> { Arc::new(Overlay { record: false, index: Mutex::new(index) }) }
/// The open's own pack on this thread (oklib::pack_scope), else the process-wide overlay.
fn overlay() -> Option<Arc<Overlay>> {
    if let Some(scope) = crate::oklib::pack_scope() { return Some(scope.overlay.clone()); }
    OVERLAY.read().unwrap().clone()
}
/// The overlay answers lookups only when replaying an OK card's pack. While recording it is write-only:
/// the card being converted must read the real zipmods, so that every query reaches the recorder.
fn replay_overlay() -> Option<Arc<Overlay>> { overlay().filter(|o| !o.record) }
fn recording_overlay() -> Option<Arc<Overlay>> { overlay().filter(|o| o.record) }
fn overlay_file(key: &str, entry: Entry) {
    if let Some(o) = recording_overlay() { o.index.lock().unwrap().files.insert(key.to_owned(), entry); }
}
fn content_entry(path: &Path, bytes: &[u8]) -> Entry {
    if is_unity(path, bytes) { Entry::Model(crate::oklib::content_id(bytes), bytes.len() as u64) } else { Entry::Data(bytes.to_vec()) }
}

/// Where a real archive's entry reads are logged.
#[derive(Clone)]
enum Sink { State(Arc<State>), Overlay(Arc<Overlay>) }
impl Sink {
    fn with<R>(&self, f: impl FnOnce(&mut Index) -> R) -> R {
        match self {
            Sink::State(st) => { let r = f(&mut st.index.lock().unwrap()); st.dirty.store(true, std::sync::atomic::Ordering::Relaxed); r }
            Sink::Overlay(o) => f(&mut o.index.lock().unwrap()),
        }
    }
}
static FALLBACK_USED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets the fallback directories (empty: closed replay, the default).
pub fn set_fallback(roots: Vec<Fallback>) {
    *FALLBACK.write().unwrap() = roots;
    FALLBACK_GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// What an original card's open sees under the library's `mods/` (oklib::with_zipmods): only the archives the card
/// needs -- the shared mods (okstrict::shared_mods_visible), the archives beside the card, and the ones declaring the
/// GUIDs it names. Every question about "the whole mods tree" (list catalogue, GUID index, StripAll migrations,
/// MaterialEditor shaders, bundle overrides, UncensorSelector sources, the zip-list signature) walks the tree through
/// `read_dir`, so they all read just these. Without it an original card's open read the manifests and listings of all
/// ~7300 archives the library records, several times over (2026-11-22, the user: reading an original card should not
/// scan every mod, only the mods it needs). OK_WHOLE_MODS_TREE=1: the whole tree again.
pub struct NarrowMods {
    /// Logical keys (`mods/...`, lower case) of the archives the card needs.
    zips: std::collections::HashSet<String>,
    /// Their file names (lower case): the fallback exposes a card's archives as `mods/<file name>` too.
    names: std::collections::HashSet<String>,
    /// Every folder on the way to one of `zips`.
    dirs: std::collections::HashSet<String>,
    /// Sorted keys, for `fallback_identity`.
    identity: String,
}
impl NarrowMods {
    /// The view of the archives at `paths` (installation files, the card's directory) and the library-relative
    /// `keys` (`mods/...`). The library's records of the same archives (same file name, its own folders) join them.
    pub fn new(game: &Path, paths: &[PathBuf], keys: &[String]) -> NarrowMods {
        let mut zips: std::collections::HashSet<String> = keys.iter().map(|k| k.to_ascii_lowercase()).collect();
        let mut names = std::collections::HashSet::new();
        let game = normalize(game);
        for p in paths {
            let Some(name) = p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()) else { continue };
            zips.insert(format!("mods/{name}"));
            // The installation's own folders (its mods/ is the last fallback, listed with the library's).
            let n = normalize(p);
            if let Some(rest) = n.strip_prefix(&game).and_then(|r| r.strip_prefix('/')).filter(|r| r.starts_with("mods/")) { zips.insert(rest.to_owned()); }
            names.insert(name);
        }
        for k in zips.clone() { if let Some(name) = k.rsplit('/').next() { names.insert(name.to_owned()); } }
        // The library's records of these archives, wherever its tree keeps them.
        if let Some(st) = state() {
            let index = st.index.lock().unwrap();
            for k in index.zips.keys() {
                if k.rsplit('/').next().is_some_and(|n| names.contains(n)) { zips.insert(k.clone()); }
            }
        }
        let mut dirs = std::collections::HashSet::new();
        for k in &zips {
            let mut d = k.as_str();
            while let Some((parent, _)) = d.rsplit_once('/') { dirs.insert(parent.to_owned()); d = parent; }
        }
        let mut sorted: Vec<&String> = zips.iter().collect();
        sorted.sort();
        let identity = sorted.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(";");
        NarrowMods { zips, names, dirs, identity }
    }
    /// The archives the card needs (logical keys), for logs.
    pub fn len(&self) -> usize { self.zips.len() }
    fn visible(&self, key: &str, dir: bool) -> bool {
        if dir { self.dirs.contains(key) || crate::okstrict::shared_mods_visible(key, true) }
        else {
            self.zips.contains(key) || key.rsplit('/').next().is_some_and(|n| self.names.contains(n))
                || crate::okstrict::shared_mods_visible(key, false)
        }
    }
}
/// **The gate under the listing.** An open's view is applied where directories are listed (`read_dir`), which is
/// enough for anything that finds archives by walking -- but not for a caller that already holds a path. One of those
/// is how a card ended up opening 14,926 archives (2026-12-17). So the view is asked again at the one door every
/// archive goes through: an archive under some `mods/` that the view does not show is **refused**, and the open goes
/// on as if the file were not there -- which is exactly what the player's installation looks like when they do not
/// have that mod.
///
/// Refused once per distinct path per process, with the ok_extract frames that asked for it, through
/// `profile::line` (the reader's game process keeps no stderr, so an `eprintln!` here would be silent in the one
/// place this matters -- the same lesson as `tree_trace`).
///
/// Only archives under a `mods/` folder are gated: the library's own `abdata` bundles, a card's pack and the
/// conversion commands' reads are not what this is about. With no view active (a conversion, the offline tools)
/// nothing is refused.
/// The decision alone, with nothing said or counted (`narrow_allows_archive` says it; `refuses_archive_now` asks).
fn narrow_view_admits(path: &Path) -> bool {
    if PHYSICAL_INDEX_READ.with(std::cell::Cell::get) { return true; }
    let Some(view) = narrow_mods() else { return true };
    let lower = normalize(path).to_ascii_lowercase();
    let Some((_, rest)) = lower.split_once("/mods/") else { return true };
    let name = rest.rsplit('/').next().unwrap_or(rest);
    if !(name.ends_with(".zipmod") || name.ends_with(".zip")) { return true; }
    view.visible(&format!("mods/{rest}"), false)
}
/// **Would `open_zip` refuse this archive right now** -- the narrow view's gate or the gate of a card being opened
/// (`may_really_open`) -- asked without counting or saying anything. For an answer that is remembered: a refusal is
/// this moment's, not the archive's, and remembering it outlives the open that caused it (`mods::zipmod_migrations_memo`).
pub(crate) fn refuses_archive_now(path: &Path) -> bool { !narrow_view_admits(path) || !really_open_admits(path) }
fn narrow_allows_archive(path: &Path) -> bool {
    if narrow_view_admits(path) { return true; }
    let norm = normalize(path);
    let lower = norm.to_ascii_lowercase();
    static SAID: Mutex<Option<std::collections::HashSet<String>>> = Mutex::new(None);
    let first = SAID.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).insert(norm.clone());
    if first {
        let bt = std::backtrace::Backtrace::force_capture().to_string();
        let who: Vec<&str> = bt.lines().map(str::trim)
            .filter(|l| l.contains("ok_extract::") && !l.contains("gamefs::open_zip") && !l.contains("narrow_allows_archive"))
            .take(4).collect();
        // **The combination that is always our own bug**: a compatibility resolve filled this card's GUID in for a
        // bare id and then the same open locked that mod's file out, so the row is missing, the textures resolve to
        // nothing, and the part is drawn with the 8x8 opaque stand-in (四宮輝夜's eyeline as a black board,
        // 2026-12-17) or dropped entirely. Said loudly because no card can cause it.
        if crate::mods::is_compatibility_archive(&lower) {
            crate::profile::line(format!("ok-extract: OUR BUG -- the compatibility resolve named {norm} for one of \
                this card's bare ids and this open then refused to read it. The part will be drawn with no material \
                or be missing. The view (oklib::card_zipmods) and the resolve step must name the same files \
                (mods::compatibility_resolves)."));
        }
        crate::profile::line(format!("ok-extract: refused to open {norm}: this card's open does not name it, it is \
            not beside the card and it is not a shared mod -- opening with it missing, as a machine without that mod \
            would. Asked for by:\n  {}", who.join("\n  ")));
    }
    false
}

static NARROW: RwLock<Option<Arc<NarrowMods>>> = RwLock::new(None);

pub(crate) fn narrow_relative_archives() -> Option<std::collections::HashSet<String>> {
    let narrow = narrow_mods()?;
    Some(narrow.zips.iter().filter_map(|key| key.strip_prefix("mods/").map(str::to_owned)).collect())
}
/// Sets (or clears) the original card's narrow mods view; a new view for every memo keyed by the fallback.
pub fn set_narrow_mods(view: Option<NarrowMods>) {
    *NARROW.write().unwrap() = view.map(Arc::new);
    FALLBACK_GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}
/// The narrow view, on the threads of the open that set it (not the reader's prewarm, outside every open).
fn narrow_mods() -> Option<Arc<NarrowMods>> {
    if not_this_opens() { return None; }
    NARROW.read().unwrap().clone()
}
/// Whether an original card's narrow mods view is active on this thread (diagnostics, tests).
pub fn narrow_mods_active() -> bool { narrow_mods().is_some() }

#[cfg(test)]
mod narrow_mods_tests {
    use super::*;
    /// The narrow view shows the card's archives (at the installation's folders, as `mods/<file name>` and under the
    /// library's own folders by file name) and the folders leading to them, nothing else of the tree.
    #[test]
    fn narrow_view_lists_only_the_needed_archives() {
        let game = Path::new("X:/Game");
        let view = NarrowMods::new(game, &[PathBuf::from("X:/Game/mods/ZZ Narrow Pack/Sub/[Who] ZZ Narrow Hair.zipmod"),
            PathBuf::from("X:/Cards/zz-narrow-beside.zipmod")], &["mods/zz narrow lib/zz-narrow-lib.zipmod".to_owned()]);
        for (key, dir) in [("mods/zz narrow pack", true), ("mods/zz narrow pack/sub", true),
            ("mods/zz narrow pack/sub/[who] zz narrow hair.zipmod", false), ("mods/[who] zz narrow hair.zipmod", false),
            ("mods/zz-narrow-beside.zipmod", false), ("mods/zz narrow lib", true), ("mods/zz narrow lib/zz-narrow-lib.zipmod", false),
            // the same archive under another folder of the library's tree (found by its file name)
            ("mods/zz elsewhere/zz-narrow-lib.zipmod", false)] {
            assert!(view.visible(key, dir), "{key} should be listed");
        }
        for (key, dir) in [("mods/zz other pack", true), ("mods/zz narrow pack/zz-other.zipmod", false), ("mods/zz narrow pack/other", true)] {
            assert!(!view.visible(key, dir), "{key} should not be listed");
        }
    }
}
/// Zipmods exposed by the current fallback (archives named by the card, plus a card directory marker).
pub fn fallback_summary() -> (usize, usize) {
    let Some(roots) = fallback_roots() else { return Default::default() };
    (roots.iter().map(|f| f.files.len()).sum(), roots.iter().filter(|f| f.loose_mods).count())
}
/// Changes whenever the fallback or the overlay does (a key part of memos of the tree it serves).
/// Its own for a thread that does not see them (`not_this_opens`): what such a thread works out is not the open's.
pub fn fallback_generation() -> u64 {
    FALLBACK_GENERATION.load(std::sync::atomic::Ordering::Relaxed) | if not_this_opens() { 1 << 63 } else { 0 }
}
/// Declare that what the fallback can serve has changed, when nothing in this module changed it: the user installed
/// a mod and asked for the index to be rebuilt (`modsindex::reindex`). Everything keyed on the generation -- the
/// synthesized tree's walk memo (`mods::collect_zipmods`), `fallback_identity`, the library memos, the index's own
/// view listing (`modsindex::view`) -- then answers again instead of handing back what it worked out before the mod
/// was there. It prints, because a generation bump throws work away and a silent one reads like nothing happened.
pub fn bump_generation(why: &str) {
    let to = FALLBACK_GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    crate::profile::line(format!("OKFS fallback generation -> {to} ({why})"));
}

/// Whether a replaying gateway would answer reads of this path from the library's records instead of the disk.
/// `modsindex::reindex` must read the real tree -- seeing a mod installed after the library was built is the whole
/// point -- and this is the one condition under which it would not: the path lies inside the active library's root,
/// so `logical` gives it a key and `open_zip`/`zip_memo` hand back the recorded answer. A real installation's
/// `mods/` is not inside the library, which is what makes an in-process rebuild sound; it is checked rather than
/// assumed, because that failure would be silent and its result would look right.
pub fn replay_serves(path: &Path) -> bool {
    state().filter(|st| st.mode == Mode::Replay).and_then(|st| logical(&st, path)).is_some()
}
/// Identity of what the fallback can serve (each archive's path, size and time; the card directory's
/// archives): part of the cache key of sessions built with it. Worked out once per fallback generation: in-process
/// memos key on it (MaterialEditor shader registrations, library memos), ~1000 times a card conversion at ~1 ms each
/// (a stat of every archive and a listing of the card directory).
pub fn fallback_identity() -> String {
    if not_this_opens() { return String::new(); }
    static LAST: Mutex<Option<(u64, String)>> = Mutex::new(None);
    let generation = FALLBACK_GENERATION.load(std::sync::atomic::Ordering::Relaxed);
    if let Some((g, identity)) = LAST.lock().unwrap_or_else(|e| e.into_inner()).as_ref() { if *g == generation { return identity.clone(); } }
    let identity = fallback_identity_now();
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some((generation, identity.clone()));
    identity
}
fn fallback_identity_now() -> String {
    let Some(roots) = fallback_roots() else { return Default::default() };
    let mut out = String::new();
    let mut roots_seen = Vec::new();
    // An original card's narrow view (NarrowMods) is the tree: its archives, not every one of the installation's.
    let narrow = NARROW.read().unwrap().clone();
    if let Some(view) = &narrow { out.push_str(&format!("narrow {};", view.identity)); }
    let mut add = |p: &Path| {
        let m = std::fs::metadata(p).ok();
        out.push_str(&format!("{}|{}|{:?};", normalize(p), m.as_ref().map_or(0, |m| m.len()), m.and_then(|m| m.modified().ok())));
    };
    for f in roots.iter() {
        for p in &f.files { add(p); }
        if f.loose_mods {
            let mut loose: Vec<PathBuf> = std::fs::read_dir(&f.root).into_iter().flatten().flatten().map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zipmod") || e.eq_ignore_ascii_case("zip"))).collect();
            loose.sort();
            for p in &loose { add(p); }
        }
        if f.installation && !f.root.as_os_str().is_empty() && narrow.is_some() {
            roots_seen.push(normalize(&f.root));
        } else if f.installation && !f.root.as_os_str().is_empty() {
            // The reader indexed this installation at its start: every answer about its mods comes from that index, so
            // its signature is the tree's. Signing the tree itself lists and states all ~7300 archives on the first
            // open of a process (2026-12-22).
            let mods = f.root.join("mods");
            let tree = crate::modsindex::installed_signature(&mods).unwrap_or_else(|| format!("{:016x}", crate::list::zip_list_sig(&mods)));
            roots_seen.push(format!("{} {tree}", normalize(&f.root)));
        } else if !f.root.as_os_str().is_empty() && !f.loose_mods { roots_seen.push(normalize(&f.root)); }
    }
    for r in roots_seen { out.push_str(&format!("root {r};")); }
    drop(roots);
    if let Some(own) = card_settings() { out.push_str(&format!("settings {};", crate::oklib::hex(&crate::oklib::hash16(format!("{own:?}").as_bytes())))); }
    // The UncensorSelector configuration a library session would read (installation, card directory, project).
    for p in crate::mods::uncensor_config_candidates() {
        let m = std::fs::metadata(&p).ok();
        out.push_str(&format!("cfg {}|{}|{:?};", normalize(&p), m.as_ref().map_or(0, |m| m.len()), m.and_then(|m| m.modified().ok())));
    }
    out
}
pub fn reset_fallback_used() {
    // Only this thread's own open (at an open's start its pack is not mounted yet: never another card's flag).
    if let Some(scope) = crate::oklib::current_pack_scope() { scope.fallback_used.store(false, std::sync::atomic::Ordering::Relaxed); }
    FALLBACK_USED.store(false, std::sync::atomic::Ordering::Relaxed);
}
/// The open on this thread read installed zipmods (its own flag when it has a pack, so cards opening at once do not mix).
fn mark_fallback_used() {
    if let Some(scope) = crate::oklib::pack_scope() { scope.fallback_used.store(true, std::sync::atomic::Ordering::Relaxed); }
    FALLBACK_USED.store(true, std::sync::atomic::Ordering::Relaxed);
}
/// Whether anything was served from a fallback directory since `reset_fallback_used`.
pub fn fallback_used() -> bool {
    // (the open on this thread: after it, as at the end of session_open, the process-wide flag)
    if let Some(scope) = crate::oklib::current_pack_scope() { return scope.fallback_used.load(std::sync::atomic::Ordering::Relaxed); }
    FALLBACK_USED.load(std::sync::atomic::Ordering::Relaxed)
}

fn is_mods_key(key: &str) -> bool { key == "mods" || key.starts_with("mods/") }

fn split_author_tags(name: &str) -> (Vec<&str>, &str) {
    let mut tags = Vec::new();
    let mut s = name.trim();
    while let Some(rest) = s.strip_prefix('[') {
        let Some((tag, after)) = rest.split_once(']') else { break };
        let trimmed = after.trim_start();
        if trimmed.split('.').next().is_some_and(|stem| stem.len() >= 3) {
            let tag = tag.trim();
            if !tag.is_empty() {
                tags.push(tag);
            }
            s = trimmed;
        } else {
            break;
        }
    }
    (tags, s)
}

pub fn same_archive_name(a: &str, b: &str) -> bool {
    if a.eq_ignore_ascii_case(b) {
        return true;
    }
    let (ta, sa) = split_author_tags(a);
    let (tb, sb) = split_author_tags(b);
    if !sa.eq_ignore_ascii_case(sb) {
        return false;
    }
    let subset = |xs: &[&str], ys: &[&str]| {
        xs.iter().all(|x| ys.iter().any(|y| x.eq_ignore_ascii_case(y)))
    };
    subset(&ta, &tb) || subset(&tb, &ta)
}

fn zip_unity3d_entries(path: &Path) -> Vec<(String, u64)> {
    static CACHE: std::sync::OnceLock<Mutex<std::collections::HashMap<PathBuf, Vec<(String, u64)>>>> = std::sync::OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(hit) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(path).cloned() {
        return hit;
    }
    let mut out = Vec::new();
    if let Ok(file) = std::fs::File::open(path) {
        if let Ok(mut zip) = zip::ZipArchive::new(std::io::BufReader::new(file)) {
            for i in 0..zip.len() {
                if let Ok(f) = zip.by_index_raw(i) {
                    let n = f.name().replace('\\', "/").to_ascii_lowercase();
                    if n.ends_with(".unity3d") {
                        out.push((n, f.size()));
                    }
                }
            }
        }
    }
    cache.lock().unwrap_or_else(|e| e.into_inner()).insert(path.to_owned(), out.clone());
    out
}

fn recorded_zip_matches_file(key: &str, candidate: &Path) -> bool {
    let Some(st) = state() else { return false };
    let recorded_bundles: Vec<(String, u64)> = {
        let index = st.index.lock().unwrap();
        let Some(z) = index.zips.get(key) else { return false };
        z.names.iter()
            .filter_map(|(n, sz, _, dir)| (!*dir && n.to_ascii_lowercase().ends_with(".unity3d")).then(|| (n.replace('\\', "/").to_ascii_lowercase(), *sz)))
            .collect()
    };
    if recorded_bundles.is_empty() { return false; }
    let cand_bundles = zip_unity3d_entries(candidate);
    recorded_bundles.iter().any(|(n, sz)| cand_bundles.iter().any(|(cn, csz)| cn == n && (csz == sz || *sz == 0)))
}

fn real_zip_matches_recorded(names: &[(String, u64, u32, bool)], real_path: &Path) -> bool {
    type Key = (PathBuf, u64, u128);
    static CACHE: std::sync::OnceLock<Mutex<std::collections::HashMap<Key, Vec<(String, u64, bool)>>>> = std::sync::OnceLock::new();
    let Ok(meta) = std::fs::metadata(real_path) else { return false };
    let modified = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
    let cache_key = (real_path.to_owned(), meta.len(), modified);
    let cache = CACHE.get_or_init(Default::default);
    let cached = cache.lock().unwrap_or_else(|e| e.into_inner()).get(&cache_key).cloned();
    let actual = if let Some(hit) = cached {
        hit
    } else {
        let Ok(file) = std::fs::File::open(real_path) else { return false };
        let Ok(mut zip) = zip::ZipArchive::new(std::io::BufReader::new(file)) else { return false };
        let mut list = Vec::with_capacity(zip.len());
        for i in 0..zip.len() {
            match zip.by_index_raw(i) {
                Ok(f) => list.push((f.name().replace('\\', "/").to_ascii_lowercase(), f.size(), f.is_dir())),
                Err(_) => return false,
            }
        }
        let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        if guard.len() >= 16_384 { guard.clear(); }
        guard.insert(cache_key, list.clone());
        list
    };
    names.len() == actual.len()
        && names.iter().zip(&actual).all(|((n, sz, _, dir), (an, asz, adir))| {
            *sz == *asz && *dir == *adir && n.replace('\\', "/").eq_ignore_ascii_case(an)
        })
}

fn exact_fallback_file(key: &str) -> Option<PathBuf> {
    if !is_mods_key(key) { return None; }
    let roots = fallback_roots()?;
    let recording = recording_overlay().is_some();
    let top_name = key.strip_prefix("mods/").filter(|rest| !rest.contains('/'));
    for f in roots.iter() {
        if f.installation && recording { continue; }
        if !f.root.as_os_str().is_empty() {
            let direct = f.root.join(key);
            if direct.is_file() { return Some(direct); }
            if let (true, Some(name)) = (f.loose_mods, top_name) {
                let p = f.root.join(name);
                if p.is_file() { return Some(p); }
            }
        }
        if let Some(name) = top_name {
            if let Some(p) = f.files.iter().find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(name)) && p.is_file()) {
                return Some(p.clone());
            }
        }
    }
    None
}

fn held_zip_names(st: &State) -> Arc<std::collections::HashSet<String>> {
    static HELD: std::sync::OnceLock<Mutex<std::collections::HashMap<String, Arc<std::collections::HashSet<String>>>>> = std::sync::OnceLock::new();
    let map = HELD.get_or_init(Default::default);
    if let Some(hit) = map.lock().unwrap_or_else(|e| e.into_inner()).get(&st.root).cloned() {
        return hit;
    }
    let keys: Vec<String> = st.index.lock().unwrap().zips.keys().cloned().collect();
    let set: std::collections::HashSet<String> = keys.into_iter()
        .filter(|k| !zip_lacks_models(st, k))
        .filter_map(|k| k.rsplit('/').next().map(|n| n.to_ascii_lowercase()))
        .collect();
    let arc = Arc::new(set);
    map.lock().unwrap_or_else(|e| e.into_inner()).insert(st.root.clone(), arc.clone());
    arc
}

/// Resolves a logical `mods/.../<file>.zipmod` key against a game root whose `mods/` tree may organize
/// archives in different subfolders (e.g. `ForCharactersLoading/...`) or with an `[Author]` prefix.
pub fn resolve_mod_archive(root: &Path, key: &str) -> Option<PathBuf> {
    if root.as_os_str().is_empty() { return None; }
    let direct = root.join(key);
    if direct.is_file() { return Some(direct); }
    if !is_mods_key(key) { return None; }
    let want = key.rsplit('/').next()?;
    let want_lower = want.to_ascii_lowercase();
    if !want_lower.ends_with(".zipmod") && !want_lower.ends_with(".zip") { return None; }
    // The installation's own index knows every archive's path: no walk (`modsindex::archive_files_of`).
    // `OK_RESOLVE_ARCHIVE_WALK=1` walks as before.
    if std::env::var_os("OK_RESOLVE_ARCHIVE_WALK").is_none() {
        if let Some(files) = crate::modsindex::archive_files_of(&root.join("mods")) {
            if let Some((_, p)) = files.iter().find(|(l, _)| *l == want_lower) { return Some(p.clone()); }
            return files.iter().find(|(l, _)| same_archive_name(l, &want_lower)).map(|(_, p)| p.clone());
        }
    }
    static INDEX: std::sync::OnceLock<Mutex<std::collections::HashMap<PathBuf, Vec<(String, PathBuf)>>>> = std::sync::OnceLock::new();
    let map = INDEX.get_or_init(Default::default);
    let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
    let entries = guard.entry(root.to_owned()).or_insert_with(|| {
        let mut list = Vec::new();
        let mut stack = vec![root.join("mods")];
        while let Some(dir) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                if e.file_type().is_ok_and(|t| t.is_dir()) {
                    stack.push(p);
                } else if let Some(n) = p.file_name().map(|s| s.to_string_lossy().into_owned()) {
                    let lower = n.to_ascii_lowercase();
                    if lower.ends_with(".zipmod") || lower.ends_with(".zip") {
                        list.push((lower, p));
                    }
                }
            }
        }
        list
    });
    if let Some((_, p)) = entries.iter().find(|(l, _)| *l == want_lower) {
        return Some(p.clone());
    }
    entries.iter().find(|(l, _)| same_archive_name(l, &want_lower)).map(|(_, p)| p.clone())
}

/// What a fallback root holds, read once per root and fallback generation: whether it has a `mods` folder at all and,
/// for a loose-archive root (a card's own directory), the names it lists (lower case; None when it could not be
/// listed, so nothing is skipped). Every name is kept whatever its type: a link's `file_type` is not a file, while
/// the `metadata` that looks for the archive follows it.
struct RootProbe { has_mods_dir: bool, loose: Option<std::collections::HashSet<String>> }
/// OK_NO_ROOT_PROBE=1: every candidate is listed and stated again (to compare with the probe).
pub(crate) fn root_probe_off() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| std::env::var_os("OK_NO_ROOT_PROBE").is_some())
}
fn root_probe(root: &Path, loose_mods: bool) -> Arc<RootProbe> {
    static MEMO: std::sync::OnceLock<Mutex<(u64, std::collections::HashMap<PathBuf, Arc<RootProbe>>)>> = std::sync::OnceLock::new();
    let generation = FALLBACK_GENERATION.load(std::sync::atomic::Ordering::Relaxed);
    let memo = MEMO.get_or_init(|| Mutex::new((generation, Default::default())));
    {
        let mut memo = memo.lock().unwrap_or_else(|e| e.into_inner());
        if memo.0 != generation { *memo = (generation, Default::default()); }
        if let Some(hit) = memo.1.get(root) { return hit.clone(); }
    }
    let loose = loose_mods.then(|| std::fs::read_dir(root).ok().map(|rd| rd.flatten()
        .map(|e| e.file_name().to_string_lossy().to_ascii_lowercase()).collect())).flatten();
    let probe = Arc::new(RootProbe { has_mods_dir: root.join("mods").is_dir(), loose });
    let mut memo = memo.lock().unwrap_or_else(|e| e.into_inner());
    if memo.0 == generation { memo.1.insert(root.to_owned(), probe.clone()); }
    probe
}

/// Real paths that may serve `key`, each with whether it is the installation's (see `Fallback::installation`).
/// While a card is recorded the installation serves nothing: what the card needs from it is found through gaps.
fn fallback_candidates(key: &str) -> Vec<(PathBuf, bool)> {
    let Some(roots) = fallback_roots() else { return Default::default() };
    let mut out = Vec::new();
    if !is_mods_key(key) { return out; }
    let recording = recording_overlay().is_some();
    let file_name = key.strip_prefix("mods/").map(|rest| rest.rsplit('/').next().unwrap_or(rest));
    for f in roots.iter() {
        if f.installation && recording { continue; }
        if !f.root.as_os_str().is_empty() {
            let probe = if root_probe_off() { Arc::new(RootProbe { has_mods_dir: true, loose: None }) } else { root_probe(&f.root, f.loose_mods) };
            // Candidates under a `mods` folder this root does not have, and loose archives it does not hold, cannot
            // exist: skipping them leaves the first existing candidate the same and saves the stat. A card's own
            // directory (loose_mods) rarely has either, and every archive of the tree was stated against it: the
            // ~7000 of a library's recorded tree cost ~1 s of the first open of a process.
            let under_mods = key.len() > "mods/".len() && key.starts_with("mods/");
            if !(under_mods && !probe.has_mods_dir) {
                if let Some(resolved) = resolve_mod_archive(&f.root, key) {
                    out.push((resolved, f.installation));
                } else {
                    out.push((f.root.join(key), f.installation));
                }
            }
            if let (true, Some(name)) = (f.loose_mods, file_name) {
                if probe.loose.as_ref().is_none_or(|held| held.contains(&name.to_ascii_lowercase())) {
                    out.push((f.root.join(name), false));
                }
            }
        }
        if let Some(name) = file_name {
            let mut matched = false;
            for p in f.files.iter().filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(name))) {
                out.push((p.clone(), false));
                matched = true;
            }
            for p in f.files.iter().filter(|p| p.file_name().is_some_and(|n| {
                let s = n.to_string_lossy();
                !s.eq_ignore_ascii_case(name) && same_archive_name(&s, name)
            })) {
                out.push((p.clone(), false));
                matched = true;
            }
            if !matched {
                for p in f.files.iter().filter(|p| recorded_zip_matches_file(key, p)) {
                    out.push((p.clone(), false));
                }
            }
        }
    }
    out
}
/// First real file or directory for `key` in the fallback directories.
fn fallback_path(key: &str, want_dir: Option<bool>) -> Option<(PathBuf, std::fs::Metadata)> {
    fallback_source(key, want_dir).map(|(p, m, _)| (p, m))
}
fn coarse_zip_memo() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("OK_COARSE_ZIP_MEMO").is_some())
}

/// Which real file the fallback would serve `key` from, as (path, size, time), or "none". Unlike `fallback_source`
/// it marks nothing as used: it only names what a `library_zip_memo` value was read from.
fn fallback_serving_id(key: &str) -> Arc<String> {
    if not_this_opens() { return Arc::new("none".into()); }
    // The three whole-tree walks of an open ask for the same archive, so it is worked out once per fallback
    // generation (the generation changes with the fallback, which is what the candidates are read from).
    static MEMO: std::sync::OnceLock<Mutex<(u64, std::collections::HashMap<String, Arc<String>>)>> = std::sync::OnceLock::new();
    let generation = FALLBACK_GENERATION.load(std::sync::atomic::Ordering::Relaxed);
    let memo = MEMO.get_or_init(|| Mutex::new((generation, Default::default())));
    {
        let mut memo = memo.lock().unwrap_or_else(|e| e.into_inner());
        if memo.0 != generation { *memo = (generation, Default::default()); }
        if let Some(hit) = memo.1.get(key) { return hit.clone(); }
    }
    let mut id = Arc::new(String::from("none"));
    for (path, _) in fallback_candidates(key) {
        if let Ok(m) = std::fs::metadata(&path) {
            if !m.is_dir() {
                id = Arc::new(format!("{}|{}|{:?}", normalize(&path), m.len(), m.modified().ok()));
                break;
            }
        }
    }
    let mut memo = memo.lock().unwrap_or_else(|e| e.into_inner());
    if memo.0 == generation { memo.1.insert(key.to_owned(), id.clone()); }
    id
}
/// `fallback_path` plus whether the path is the installation's.
fn fallback_source(key: &str, want_dir: Option<bool>) -> Option<(PathBuf, std::fs::Metadata, bool)> {
    for (path, installation) in fallback_candidates(key) {
        if let Ok(m) = std::fs::metadata(&path) {
            if want_dir.is_none_or(|d| d == m.is_dir()) {
                mark_fallback_used();
                return Some((path, m, installation));
            }
        }
    }
    None
}
/// Real listings of `key` in the fallback directories (the card directory adds its zipmods to `mods`).
fn fallback_listing(key: &str) -> Option<Vec<(String, bool)>> {
    if !is_mods_key(key) { return None; }
    let Some(roots) = fallback_roots().map(|r| r.clone()) else { return None };
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut found = false;
    let mut add = |name: String, dir: bool| { if !out.iter().any(|(n, _)| n.eq_ignore_ascii_case(&name)) { out.push((name, dir)); } };
    // Archives the library already records elsewhere under mods/ are not listed twice. Only the mods root lists
    // fallback archives: building this set for every listed directory cost ~1.3 s per walk of the mods tree.
    let recorded: Option<Arc<std::collections::HashSet<String>>> = if key != "mods" { None } else { state().map(|st| held_zip_names(&st)) };
    let add_zip = |name: String, add: &mut dyn FnMut(String, bool)| {
        let lower = name.to_ascii_lowercase();
        let already_held = recorded.as_ref().is_some_and(|set| set.contains(&lower));
        if (lower.ends_with(".zipmod") || lower.ends_with(".zip")) && !already_held { add(name, false); }
    };
    let recording = recording_overlay().is_some();
    for f in &roots {
        if f.installation && recording { continue; }
        if !f.root.as_os_str().is_empty() {
            if let Ok(rd) = std::fs::read_dir(f.root.join(key)) {
                found = true;
                for e in rd.flatten() { add(e.file_name().to_string_lossy().into_owned(), e.file_type().map(|t| t.is_dir()).unwrap_or(false)); }
            }
        }
        if key == "mods" {
            if f.loose_mods {
                if let Ok(rd) = std::fs::read_dir(&f.root) {
                    for e in rd.flatten() {
                        if e.file_type().is_ok_and(|t| t.is_file()) { found = true; add_zip(e.file_name().to_string_lossy().into_owned(), &mut add); }
                    }
                }
            }
            for p in &f.files {
                if let Some(name) = p.file_name() { found = true; add_zip(name.to_string_lossy().into_owned(), &mut add); }
            }
        }
    }
    if found { Some(out) } else { None }
}

thread_local! {
    static PHYSICAL_INDEX_READ: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// An installation index worker reads disk independently of a card's mounted view.
pub(crate) fn physical_index_read<T>(read: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) { PHYSICAL_INDEX_READ.with(|flag| flag.set(self.0)); }
    }
    let _restore = Restore(PHYSICAL_INDEX_READ.with(|flag| flag.replace(true)));
    read()
}

fn state() -> Option<Arc<State>> {
    if PHYSICAL_INDEX_READ.with(std::cell::Cell::get) { return None; }
    STATE.read().unwrap().clone()
}

/// True when `root` is the OK base library being replayed: a session opened from it reads OK data only (and the
/// card's own zipmods through the fallback), never project copies of Unity files such as the uncensor pack.
pub fn serves_from_library(root: &Path) -> bool {
    state().is_some_and(|st| st.mode == Mode::Replay && normalize(root) == st.root)
}

pub fn normalize(path: &Path) -> String {
    // `\` is `/`, a leading `//?/` goes. (Every file query normalizes a path: one string and the part list.)
    let lossy = path.to_string_lossy();
    let sep = |c: char| c == '/' || c == '\\';
    let s: &str = &lossy;
    let mut head = s.chars();
    let s = match (head.next(), head.next(), head.next(), head.next()) {
        (Some(a), Some(b), Some('?'), Some(d)) if sep(a) && sep(b) && sep(d) => &s[4..],
        _ => s,
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in s.split(sep) {
        match part {
            "" | "." => { if parts.is_empty() && s.starts_with(sep) { parts.push(""); } }
            ".." => { parts.pop(); }
            p => parts.push(p),
        }
    }
    let mut out = parts.join("/");
    out.make_ascii_lowercase();
    out
}

fn logical(st: &State, path: &Path) -> Option<String> {
    let n = normalize(path);
    if n == st.root { return Some(String::new()); }
    let installed;
    let rest = match n.strip_prefix(&st.root).and_then(|r| r.strip_prefix('/')) {
        Some(rest) => rest,
        None => { installed = installation_mods_key(&n)?; installed.as_str() }
    };
    // Library bookkeeping and the extractor's own caches are not game data.
    if rest.split('/').any(|p| p == "oklib.json" || p.starts_with("calls.ok") || p.starts_with("sources.ok")) { return None; }
    // The library's own working area (verification outputs, packs being recorded) is not game data.
    if rest == "work" || rest.starts_with("work/") || rest == "models" || rest.starts_with("models/") { return None; }
    // Cards and coordinates are the user's own data, never library content.
    if rest.starts_with("userdata/") && !rest.starts_with("userdata/config") { return None; }
    Some(rest.to_owned())
}

/// **An archive of the installation, named by its real path, while a card is being turned into an OK card**: its key
/// under the library (`mods/<path in the installation's mods>`), so the read is recorded into the card's pack.
///
/// A conversion finds the card's zipmods by a point query on the installation's index, which names them by their
/// real path (`modsindex::guid_archive`, since 2026-11-24 -- `tree_answers::ALSO` is the same fix for the answers).
/// `logical` only knew the library's root, so every read through such a path went to `open_real(path, None)`: read,
/// drawn, and **neither recorded nor charged as a gap** -- and the gap is what the conversion counts on to mount the
/// zipmod and read it again (`Fallback::installation`). The card's strict open then asks the same archive under the
/// library (`<library>/mods/...`, the recorded GUID answer rebased), finds only the names the library keeps, and
/// fails: `GAMEFS zip-entry mods/sideloader modpack/nashi/[nashi]babydoll.zipmod|abdata/chara/nashi/ns_babydoll.unity3d`
/// on a freshly converted 19重绘爱莉希雅女仆, C049's Denia, Tekken and birthmark entries (2026-12-21,
/// Docs/ERROR_LOG.md). Only while recording: a reader's open of an original card reads the installation as before.
fn installation_mods_key(normalized: &str) -> Option<String> {
    if !crate::oklib::recording_card_pack() { return None; }
    let roots = fallback_roots()?;
    roots.iter().filter(|f| f.installation && !f.root.as_os_str().is_empty()).find_map(|f| {
        let root = normalize(&f.root);
        let rest = normalized.strip_prefix(&root)?.strip_prefix('/')?;
        let (head, tail) = rest.split_once('/')?;
        head.eq_ignore_ascii_case("mods").then(|| format!("mods/{}", tail.to_ascii_lowercase()))
    })
}

pub fn index_path(dir: &Path) -> PathBuf { dir.join("sources.okidx") }

pub fn activate(mode: Mode, root: &Path, library: &Path) -> Result<(), String> {
    if mode == Mode::Replay {
        // The library's own content arrives through this one mapping, not through per-file opens, so without this
        // line a log of real opens would show the library as nothing at all and read like "it was never used".
        note_real_open("index", &index_path(library));
        if let Some((index, map)) = mapped_index(library) {
            *INDEX_MAP.write().unwrap() = Some(map);
            *STATE.write().unwrap() = Some(Arc::new(State { mode, root: normalize(root), index: Mutex::new(index), dirty: false.into() }));
            return Ok(());
        }
    }
    let index = match std::fs::read(index_path(library)) {
        Ok(bytes) => {
            let raw = lz4_flex::block::decompress_size_prepended(&bytes).map_err(|e| e.to_string())?;
            bincode::deserialize(&raw).map_err(|e| e.to_string())?
        }
        Err(_) if mode == Mode::Record => Index::default(),
        Err(e) => return Err(format!("{}: {e}", index_path(library).display())),
    };
    *STATE.write().unwrap() = Some(Arc::new(State { mode, root: normalize(root), index: Mutex::new(index), dirty: false.into() }));
    Ok(())
}

pub fn save(library: &Path) -> Result<(), String> {
    let Some(st) = state() else { return Ok(()); };
    if st.mode != Mode::Record || !st.dirty.swap(false, std::sync::atomic::Ordering::Relaxed) { return Ok(()); }
    let raw = bincode::serialize(&*st.index.lock().unwrap()).map_err(|e| e.to_string())?;
    let tmp = index_path(library).with_extension("tmp");
    std::fs::write(&tmp, lz4_flex::block::compress_prepend_size(&raw)).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, index_path(library)).map_err(|e| e.to_string())
}

pub fn deactivate() { *STATE.write().unwrap() = None; }

/// Whether an index is mounted (a caller that needs one only for a lookup activates and deactivates its own).
pub fn state_active() -> bool { state().is_some() }

pub fn stats() -> (usize, usize, usize) {
    state().map(|st| { let i = st.index.lock().unwrap(); (i.files.len(), i.dirs.len(), i.zips.len()) }).unwrap_or_default()
}

/// A listed ancestor directory without the next path component proves the
/// path does not exist in the installation.
fn proven_absent(index: &Index, key: &str) -> bool {
    let parts: Vec<&str> = key.split('/').collect();
    for depth in (0..parts.len()).rev() {
        let dir = parts[..depth].join("/");
        if let Some(children) = index.dirs.get(&dir) {
            let next = parts[depth];
            return match children.iter().find(|(n, _)| n.eq_ignore_ascii_case(next)) {
                None => true,
                Some((_, is_dir)) => !*is_dir && depth + 1 < parts.len(),
            };
        }
    }
    false
}

fn missing(what: &str, logical: &str) {
    if let Some(store) = crate::oklib::active() { store.note_missing(format!("GAMEFS {what} {logical}")); }
}

fn not_found() -> io::Error { io::ErrorKind::NotFound.into() }

fn record(st: &State, key: String, entry: Entry) {
    let mut index = st.index.lock().unwrap();
    // Content beats presence: never downgrade an observed file to Present.
    if let (Some(Entry::Data(_) | Entry::Mapped(..) | Entry::Model(..)), Entry::Present(_)) = (index.files.get(&key), &entry) { return; }
    index.files.insert(key, entry);
    st.dirty.store(true, std::sync::atomic::Ordering::Relaxed);
}

fn is_unity(path: &Path, bytes: &[u8]) -> bool {
    crate::oklib::is_unity_bundle(bytes) || path.file_name().is_some_and(|n| n.eq_ignore_ascii_case("globalgamemanagers"))
}

fn entry_bytes(entry: &Entry) -> Option<Vec<u8>> {
    let out = entry_bytes_inner(entry);
    if let Some(bytes) = out.as_ref() { crate::unity::note_read_bytes(bytes.len()); }
    out
}

/// Whether `entry_bytes` would serve this entry, **without copying it**. A lazy zip entry (`ZipSource::Recorded`)
/// may only stand in for an eager one where this is true: the decision whether to fall back to the real archive is
/// made when the entry is opened, and it must not change because the copy moved to the first read. A `Mapped` entry
/// needs the library index's map to be mounted and to cover its range — exactly what `Entry::data` needs.
fn entry_serves(entry: &Entry) -> bool {
    match entry {
        Entry::Data(_) | Entry::Shared(_) | Entry::Model(..) => true,
        Entry::Mapped(offset, len) => {
            #[cfg(test)] if let Some(map) = TEST_INDEX_MAP.with(|m| m.borrow().clone()) { return map.get(*offset..*offset + *len).is_some(); }
            INDEX_MAP.read().unwrap().as_ref().is_some_and(|m| m.get(*offset..*offset + *len).is_some())
        }
        _ => false,
    }
}

/// OK_EAGER_ZIP_ENTRY=1: a recorded zip entry's bytes are copied when the entry is opened, as before 2026-11-18
/// (to compare with the lazy one).
fn eager_zip_entry() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("OK_EAGER_ZIP_ENTRY").is_some())
}

/// Every call copies the entry's bytes out of the library index's map or the mounted pack into an owned `Vec`
/// (`note_read_bytes` counts how much an open does of this).
fn entry_bytes_inner(entry: &Entry) -> Option<Vec<u8>> {
    match entry {
        Entry::Data(_) | Entry::Mapped(..) | Entry::Shared(_) => entry.data(),
        Entry::Model(id, _) => Some(crate::oklib::token(id)),
        _ => None,
    }
}

/// The extractor's own derived caches under the game root (`.ok_*`) are
/// bypassed in library sessions: record and replay derive the same data
/// from the observed sources instead.
fn is_cache(key: &str) -> bool { key.rsplit('/').next().is_some_and(|n| n.starts_with(".ok_")) }

static WATCH: RwLock<Option<String>> = RwLock::new(None);
static WATCHED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// Count every access through this module under `root` (None stops). Acceptance of OK cards: a card reopened from
/// OK data must not touch the original game installation.
pub fn watch_root(root: Option<&Path>) { *WATCH.write().unwrap() = root.map(normalize); WATCHED.store(0, std::sync::atomic::Ordering::Relaxed); WATCHED_OPENS.store(0, std::sync::atomic::Ordering::Relaxed); }
/// Accesses under the watched root since `watch_root`.
pub fn watched_accesses() -> usize { WATCHED.load(std::sync::atomic::Ordering::Relaxed) }
static WATCHED_OPENS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// Files under the watched root this process really **opened** since `watch_root`, as opposed to asked about.
/// `watched_accesses` counts the asking, which happens at the top of `open_zip` -- before the narrow view's gate
/// refuses it -- so a test that asserts "this archive was never read" has to count here instead, or a refusal looks
/// exactly like a read (2026-12-17).
pub fn watched_real_opens() -> usize { WATCHED_OPENS.load(std::sync::atomic::Ordering::Relaxed) }
/// OK_TREE_STAT_EAGER=1: every question about a file's size, time or presence goes to the file system again, as it did
/// before 2026-11-25 -- the directory walk re-stats each entry, the tree signature re-stats each archive, the
/// whole-tree model check asks `model_file` per entry, and one open's source signature is worked out per thread.
/// The A/B switch of §十五 in Docs/CARD_OPEN_PERF_20261117.md, and the way back if a listing ever answers stale.
pub fn eager_tree_stat() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("OK_TREE_STAT_EAGER").is_some())
}

fn note_access(path: &Path) {
    if PHYSICAL_INDEX_READ.with(std::cell::Cell::get) { return; }
    if let Some(root) = WATCH.read().unwrap().as_deref() {
        let n = normalize(path);
        if n == root || n.starts_with(&format!("{root}/")) { WATCHED.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }
    }
}

/// Where `OK_FILE_LOG` writes, if it is set: `1` (or `-`, or `stderr`) means stderr, anything else is a file the
/// lines are appended to. None when the switch is off, which is the default and costs one atomic read per open.
fn file_log_sink() -> Option<&'static Option<PathBuf>> {
    static SINK: std::sync::OnceLock<Option<Option<PathBuf>>> = std::sync::OnceLock::new();
    SINK.get_or_init(|| std::env::var_os("OK_FILE_LOG").map(|v| {
        let v = v.to_string_lossy().to_string();
        if v.is_empty() || v == "1" || v == "-" || v == "stderr" { None } else { Some(PathBuf::from(v)) }
    })).as_ref()
}

/// **Which files this process really opened from disk**, one line each, and nothing when the switch is off
/// (`OK_FILE_LOG=1` for stderr, `OK_FILE_LOG=<path>` to append to a file).
///
/// A card's open resolves its data through the library's index, the card's own pack, the card directory and the
/// installation, and from the outside the four look the same: the question "at run time, which tree did it
/// actually read?" had no answer but file access times, which cannot tell one process from another -- a tree scan
/// touched all 7351 archives in the same three minutes (B 線 2026-12-04). So this records the moment a real
/// `std::fs` open happens, with the root it belongs to, not the moment a read is *asked* for: a path served from
/// the library's index or a card pack never reaches a real open and must not be listed as if it had.
///
/// Repeats are kept: how many times an archive is opened is part of what one asks this for. Lines are prefixed
/// `OKFILE` with what did it (`read`, `zip`, `map`, `entry`) so a log can be filtered.
pub fn note_real_open(what: &str, path: &Path) {
    if PHYSICAL_INDEX_READ.with(std::cell::Cell::get) { return; }
    // Before the OK_FILE_LOG early return: the counter is what the narrow-view tests assert on, and it must not
    // depend on a diagnostic switch being set.
    if what == "zip" {
        OPENED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).0.insert(normalize(path));
    }
    if let Some(root) = WATCH.read().unwrap().as_deref() {
        let n = normalize(path);
        if n == root || n.starts_with(&format!("{root}/")) { WATCHED_OPENS.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }
    }
    let Some(sink) = file_log_sink() else { return };
    let root = {
        let fallback = FALLBACK.read().unwrap();
        let n = normalize(path);
        fallback.iter().find(|f| !f.root.as_os_str().is_empty() && n.starts_with(&normalize(&f.root)))
            .map(|f| if f.installation { "installation".to_owned() } else { normalize(&f.root) })
            // Not under any registered root. Which of the two reasons it is matters, and only this layer knows:
            // `no-gamefs` means the gateway was not mapped at all for this open (a KK card's open takes the library
            // down, oklib::without_library), so the read went straight to disk; `-` means the gateway was up and
            // this path simply belongs to none of its roots.
            .unwrap_or_else(|| if state().is_none() { "no-gamefs".to_owned() } else { "-".to_owned() })
    };
    let line = format!("OKFILE {what}\t{}\troot={root}", path.display());
    match sink {
        None => eprintln!("{line}"),
        Some(file) => {
            use std::io::Write;
            // One handle behind a mutex, not an open-append-close per line: a card opens on nine threads at once
            // and the first version let their appends interleave, so lines came out spliced into each other --
            // which is the same kind of lying log as a budget that stops silently. Whole lines or nothing.
            static OUT: Mutex<Option<std::fs::File>> = Mutex::new(None);
            let mut out = OUT.lock().unwrap_or_else(|e| e.into_inner());
            if out.is_none() { *out = std::fs::OpenOptions::new().create(true).append(true).open(file).ok(); }
            if let Some(f) = out.as_mut() { let _ = f.write_all(line.as_bytes()); let _ = f.write_all(b"\r\n"); }
        }
    }
}

pub fn read<P: AsRef<Path>>(path: P) -> io::Result<Vec<u8>> {let _spot=crate::profile::spot("read");
    let path = path.as_ref();
    note_access(path);
    let Some(st) = state() else { note_real_open("read", path); return std::fs::read(path); };
    let Some(key) = logical(&st, path) else { note_real_open("read", path); return std::fs::read(path); };
    if is_cache(&key) { return Err(not_found()); }
    match st.mode {
        Mode::Record => {
            note_real_open("read", path);
            let result = std::fs::read(path);
            match &result {
                Ok(bytes) if is_unity(path, bytes) => record(&st, key, Entry::Model(crate::oklib::content_id(bytes), bytes.len() as u64)),
                Ok(bytes) => record(&st, key, Entry::Data(bytes.clone())),
                Err(e) if e.kind() == io::ErrorKind::NotFound => record(&st, key, Entry::Missing),
                Err(_) => {}
            }
            result
        }
        Mode::Replay => {
            // On an OK card nearly every read is served right here from the card's own pack, on nine threads at once
            // (the asking thread and eight entry-prefetch helpers), through this one mutex — and the copy out of the
            // pack happens while it is held. **That is not a bottleneck**, measured: the SPOT below is 0.1–0.7 ms
            // over 227–320 reads of a cold open. For a single mutex the sum over threads of the time inside the
            // critical section **is** serialised wall time (nothing in it can overlap), so unlike other SPOT sums
            // this one may be read directly — and it says there is nothing here to win. Copying outside the lock
            // was tried on 2026-11-18 and put back; what the window is actually limited by is the first touch of the
            // pack's pages (see `Docs/CARD_OPEN_PERF_20261117.md` 第二节).
            if let Some(o) = replay_overlay() {
                let _section = crate::profile::spot("overlay index section");
                if let Some(bytes) = o.index.lock().unwrap().files.get(&key).and_then(entry_bytes) { return Ok(bytes); }
            }
            // An OK card's open: a third-party mod's file only from its own pack (okstrict.rs).
            if crate::okstrict::active().is_some() && !crate::okstrict::library_path(&key) {
                let entry = st.index.lock().unwrap().files.get(&key).map(portable);
                if let Some(entry) = &entry {
                    if let Some(bytes) = entry_bytes(entry) {
                        if crate::okstrict::complete(|a| { a.index.files.insert(key.clone(), entry.clone()); }) { return Ok(bytes); }
                    }
                }
                // Converting: what the library does not hold is the zipmods' (read below and recorded).
                if !crate::okstrict::converting() {
                    if entry.is_some() { missing("read", &key); }
                    return Err(not_found());
                }
            }
            // The game's settings (shadow ramp, UncensorSelector) are the installation's when one is given, not the
            // ones the library recorded; a card being made carries them.
            if INSTALLATION_SETTINGS.contains(&key.as_str()) {
                if let Some(bytes) = card_settings().and_then(|s| s.get(&key).cloned()).or_else(|| settings_installation().and_then(|g| { let p = g.join(&key); note_real_open("read", &p); std::fs::read(p).ok() })) {
                    overlay_file(&key, Entry::Data(bytes.clone()));
                    return Ok(bytes);
                }
            }
            let index = st.index.lock().unwrap();
            if let Some(bytes) = index.files.get(&key).and_then(entry_bytes) { return Ok(bytes); }
            // A directory read as a file (a path built from an empty bundle name): not found, which is the answer.
            if index.dirs.contains_key(&key) { return Err(not_found()); }
            let known = index.files.get(&key).cloned();
            let absent = known.is_none() && proven_absent(&index, &key);
            drop(index);
            if let Some((real, _)) = fallback_path(&key, Some(false)) {
                note_real_open("read", &real);
                let result = std::fs::read(&real);
                if let Ok(bytes) = &result { overlay_file(&key, content_entry(&real, bytes)); }
                return result;
            }
            match known {
                Some(Entry::Present(_)) => { missing("read", &key); Err(not_found()) }
                Some(_) => Err(not_found()),
                None => { if !absent { missing("read", &key); } Err(not_found()) }
            }
        }
    }
}

/// `read` for bundle sources: a large file of the real installation (no library active for it) is mapped instead
/// of copied into memory. Library content and recording go through `read`.
pub(crate) fn read_source<P: AsRef<Path>>(path: P) -> io::Result<crate::unity::SourceBytes> {
    let path = path.as_ref();
    let direct = match state() { None => true, Some(st) => logical(&st, path).is_none() };
    if direct && std::fs::metadata(path).is_ok_and(|m| m.len() >= crate::unity::MAP_AT_LEAST) {
        note_access(path);
        note_real_open("map", path);
        return crate::unity::SourceBytes::file(path);
    }
    read(path).map(crate::unity::SourceBytes::from)
}

/// The installation's (or the card folder's) own bytes for a path the library serves, bypassing the library's own
/// record for it. A library model recorded before an optional query existed cannot answer that query -- its Unity
/// bytes are not in the library at all -- and this is where the real bundle still is while a game is installed.
/// It costs a real file read of a whole bundle, so a caller asks only when the answer is actually needed
/// (extract.rs `foreground_queues_of_head`). `None`: no library is active for that path, or no fallback holds it.
pub fn installation_source(path: &Path) -> Option<crate::unity::SourceBytes> {
    let st = state()?;
    let key = logical(&st, path)?;
    // `fallback_candidates` serves `mods/...` only ("vanilla data comes only from the library"), so an `abdata/...`
    // key is taken from the installation root itself; archives still go through the fallback directories.
    let real = fallback_installation().map(|g| g.join(&key)).filter(|p| p.is_file())
        .or_else(|| fallback_path(&key, Some(false)).map(|(p, _)| p))?;
    note_access(&real);
    note_real_open("map", &real);
    crate::unity::SourceBytes::file(&real).ok()
}

pub fn read_to_string<P: AsRef<Path>>(path: P) -> io::Result<String> {
    String::from_utf8(read(path)?).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

#[derive(Clone, Copy, Debug)]
pub struct FileKind { dir: bool }
impl FileKind {
    pub fn is_dir(&self) -> bool { self.dir }
    pub fn is_file(&self) -> bool { !self.dir }
    pub fn is_symlink(&self) -> bool { false }
}

#[derive(Clone, Debug)]
pub struct Metadata { len: u64, dir: bool, modified: std::time::SystemTime, created: Option<std::time::SystemTime>, attributes: u32 }
impl Metadata {
    pub fn created(&self) -> io::Result<std::time::SystemTime> { self.created.ok_or_else(|| io::ErrorKind::Unsupported.into()) }
    /// Windows file attributes of a real file (0 for library sources).
    pub fn file_attributes(&self) -> u32 { self.attributes }
    pub fn len(&self) -> u64 { self.len }
    pub fn is_dir(&self) -> bool { self.dir }
    pub fn is_file(&self) -> bool { !self.dir }
    pub fn file_type(&self) -> FileKind { FileKind { dir: self.dir } }
    pub fn modified(&self) -> io::Result<std::time::SystemTime> { Ok(self.modified) }
}
fn from_std(m: std::fs::Metadata) -> Metadata {
    #[cfg(windows)] let attributes = { use std::os::windows::fs::MetadataExt; m.file_attributes() };
    #[cfg(not(windows))] let attributes = 0;
    Metadata { len: m.len(), dir: m.is_dir(), modified: m.modified().unwrap_or(std::time::UNIX_EPOCH), created: m.created().ok(), attributes }
}
/// Library sources never change during a replay; a fixed time keeps every
/// size/mtime cache stable.
fn library_time() -> std::time::SystemTime { std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000) }

fn observe(st: &State, path: &Path, key: &str) -> Option<Entry> {
    if is_cache(key) { return Some(Entry::Missing); }
    match st.mode {
        Mode::Record => {
            let entry = match std::fs::metadata(path) {
                Ok(m) if m.is_dir() => Entry::Dir,
                Ok(m) => Entry::Present(m.len()),
                Err(_) => Entry::Missing,
            };
            record(st, key.to_owned(), entry.clone());
            Some(entry)
        }
        Mode::Replay => {
            let library = observe_library(st, key);
            if !matches!(library, Some(Entry::Missing) | None) { return library; }
            if let Some((_, m)) = fallback_path(key, None) {
                let entry = if m.is_dir() { Entry::Dir } else { Entry::Present(m.len()) };
                // Never downgrade content the overlay already holds.
                if let Some(o) = recording_overlay() { o.index.lock().unwrap().files.entry(key.to_owned()).or_insert(entry.clone()); }
                return Some(entry);
            }
            if library.is_none() { missing("stat", key); }
            library
        }
    }
}

fn observe_library(st: &State, key: &str) -> Option<Entry> {
    if let Some(o) = replay_overlay() {
        if let Some(entry) = observe_in(&o.index.lock().unwrap(), key) { if !matches!(entry, Entry::Missing) { return Some(entry); } }
    }
    let index = st.index.lock().unwrap();
    let found = observe_in(&index, key).or_else(|| proven_absent(&index, key).then_some(Entry::Missing));
    drop(index);
    // An OK card's open: what exists of a third-party mod is what its own pack holds (okstrict.rs).
    if let Some(entry) = found.as_ref().filter(|e| !matches!(e, Entry::Missing)) {
        if crate::okstrict::active().is_some() && !crate::okstrict::library_path(key) {
            let entry = portable(entry);
            if !crate::okstrict::complete(|a| { a.index.files.entry(key.to_owned()).or_insert(entry); }) {
                missing("stat", key);
                return Some(Entry::Missing);
            }
        }
    }
    found
}

/// A library entry as a card's pack keeps it (content left in the mapped index copied out).
fn portable(entry: &Entry) -> Entry {
    match entry { Entry::Mapped(..) | Entry::Shared(_) => Entry::Data(entry.data().unwrap_or_default()), e => e.clone() }
}

fn observe_in(index: &Index, key: &str) -> Option<Entry> {
    {
        {
            if let Some(entry) = index.files.get(key) { return Some(entry.clone()); }
            if index.dirs.contains_key(key) || index.zips.contains_key(key) {
                return Some(if index.zips.contains_key(key) { Entry::Present(0) } else { Entry::Dir });
            }
            // A listed child of an observed directory.
            let (parent, name) = key.rsplit_once('/').unwrap_or(("", key));
            if let Some(children) = index.dirs.get(parent) {
                return Some(match children.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)) {
                    Some((_, true)) => Entry::Dir,
                    Some((_, false)) => Entry::Present(0),
                    None => Entry::Missing,
                });
            }
            None
        }
    }
}

pub fn metadata<P: AsRef<Path>>(path: P) -> io::Result<Metadata> {
    note_access(path.as_ref());
    let path = path.as_ref();
    let Some(st) = state() else { return std::fs::metadata(path).map(from_std); };
    let Some(key) = logical(&st, path) else { return std::fs::metadata(path).map(from_std); };
    if st.mode == Mode::Record { observe(&st, path, &key); return std::fs::metadata(path).map(from_std); }
    match observe(&st, path, &key) {
        Some(Entry::Dir) => Ok(Metadata { len: 0, dir: true, modified: library_time(), created: None, attributes: 0 }),
        Some(Entry::Present(len)) | Some(Entry::Model(_, len)) => Ok(Metadata { len, dir: false, modified: library_time(), created: None, attributes: 0 }),
        Some(e) if e.is_data() => Ok(Metadata { len: e.data_len().unwrap_or(0) as u64, dir: false, modified: library_time(), created: None, attributes: 0 }),
        _ => Err(not_found()),
    }
}

/// Like `std::fs::symlink_metadata` for real files: a junction or symlink reports itself (reparse attribute set)
/// instead of its target. Library sources have no links, so a replay answers as `metadata`.
pub fn symlink_metadata<P: AsRef<Path>>(path: P) -> io::Result<Metadata> {
    note_access(path.as_ref());
    let path = path.as_ref();
    let Some(st) = state() else { return std::fs::symlink_metadata(path).map(from_std); };
    let Some(key) = logical(&st, path) else { return std::fs::symlink_metadata(path).map(from_std); };
    if st.mode == Mode::Record { observe(&st, path, &key); return std::fs::symlink_metadata(path).map(from_std); }
    metadata(path)
}

pub fn exists(path: &Path) -> bool { metadata(path).is_ok() }
pub fn is_file(path: &Path) -> bool { metadata(path).is_ok_and(|m| m.is_file()) }
pub fn is_dir(path: &Path) -> bool { metadata(path).is_ok_and(|m| m.is_dir()) }

/// `Path::is_file()` etc. through the gateway (`path.ok_is_file()`).
pub trait GamePath {
    fn ok_is_file(&self) -> bool;
    fn ok_exists(&self) -> bool;
    fn ok_is_dir(&self) -> bool;
}
impl GamePath for Path {
    fn ok_is_file(&self) -> bool { is_file(self) }
    fn ok_exists(&self) -> bool { exists(self) }
    fn ok_is_dir(&self) -> bool { is_dir(self) }
}
impl GamePath for str {
    fn ok_is_file(&self) -> bool { is_file(Path::new(self)) }
    fn ok_exists(&self) -> bool { exists(Path::new(self)) }
    fn ok_is_dir(&self) -> bool { is_dir(Path::new(self)) }
}
macro_rules! kind_path { ($($t:ty),*) => {$(impl GamePath for $t {
    fn ok_is_file(&self) -> bool { self.is_file() }
    fn ok_exists(&self) -> bool { true }
    fn ok_is_dir(&self) -> bool { self.is_dir() }
})*} }
kind_path!(FileKind, Metadata, std::fs::FileType, std::fs::Metadata);

pub fn canonicalize<P: AsRef<Path>>(path: P) -> io::Result<PathBuf> {
    let path = path.as_ref();
    if let Some(st) = state() {
        if let Some(key) = logical(&st, path) {
            if st.mode == Mode::Replay {
                return if exists(path) { Ok(PathBuf::from(normalize(path))) } else { Err(not_found()) };
            }
            observe(&st, path, &key);
        }
    }
    std::fs::canonicalize(path)
}

pub struct DirEntry { path: PathBuf, dir: bool, enumerated: Option<std::fs::Metadata> }
impl DirEntry {
    pub fn path(&self) -> PathBuf { self.path.clone() }
    pub fn file_name(&self) -> std::ffi::OsString { self.path.file_name().unwrap_or_default().to_owned() }
    pub fn file_type(&self) -> io::Result<FileKind> { Ok(FileKind { dir: self.dir }) }
    /// The entry itself, not a link target (as `std::fs::DirEntry::metadata`).
    /// Answered from the enumeration where the gateway has nothing to add to it (no library active, or a path outside
    /// the library's root): Windows hands the size, times and attributes over with the directory listing, while a
    /// `symlink_metadata` of each path is one file open each. A walk of an installation's `mods/` stated its ~7300
    /// entries twice over -- once here, once for the tree signature -- for about 0.25 s each (§十五 of
    /// Docs/CARD_OPEN_PERF_20261117.md). Inside a library root the record/replay bookkeeping stands, so those paths
    /// keep asking the gateway.
    pub fn metadata(&self) -> io::Result<Metadata> {
        if let Some(m) = self.enumerated.as_ref().filter(|_| !eager_tree_stat()) {
            if state().and_then(|st| logical(&st, &self.path)).is_none() {
                note_access(&self.path);
                return Ok(from_std(m.clone()));
            }
        }
        symlink_metadata(&self.path)
    }
}

pub fn read_dir<P: AsRef<Path>>(path: P) -> io::Result<std::vec::IntoIter<io::Result<DirEntry>>> {
    note_access(path.as_ref());
    let path = path.as_ref();
    // `e.metadata()` of a `std::fs::DirEntry` needs no further syscall on Windows and reports the entry itself, not a
    // link target -- the same thing `DirEntry::metadata` above answers. `dir` stays on `file_type()`, as before.
    let real = |path: &Path| -> io::Result<(Vec<(String, bool)>, Vec<Option<std::fs::Metadata>>)> {
        let (mut names, mut metadata) = (Vec::new(), Vec::new());
        for e in std::fs::read_dir(path)? {
            let e = e?;
            names.push((e.file_name().to_string_lossy().into_owned(), e.file_type().map(|t| t.is_dir()).unwrap_or(false)));
            metadata.push(e.metadata().ok());
        }
        Ok((names, metadata))
    };
    let (list, enumerated) = match state().and_then(|st| logical(&st, path).map(|k| (st, k))) {
        None => real(path)?,
        Some((st, key)) => match st.mode {
            Mode::Record => {
                let listed = real(path);
                if let Ok((list, _)) = &listed {
                    st.index.lock().unwrap().dirs.insert(key, list.clone());
                    st.dirty.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                listed?
            }
            Mode::Replay => {
                let overlaid = replay_overlay().and_then(|o| o.index.lock().unwrap().dirs.get(&key).cloned());
                // An OK card's open never lists the library's mods tree (okstrict.rs): only listings its pack holds.
                if overlaid.is_none() && is_mods_key(&key) && crate::okstrict::active().is_some() && !crate::okstrict::converting()
                    && !crate::okstrict::library_listing(&key) {
                    missing("read_dir", &key);
                    return Err(not_found());
                }
                let library = overlaid.or_else(|| st.index.lock().unwrap().dirs.get(&key).cloned());
                let mut added = false;
                let list = match (library, fallback_listing(&key)) {
                    (Some(mut list), Some(real)) => {
                        for (name, dir) in real { if !list.iter().any(|(n, _)| n.eq_ignore_ascii_case(&name)) { list.push((name, dir)); added = true; } }
                        list
                    }
                    (Some(list), None) => list,
                    (None, Some(real)) => { added = true; real }
                    (None, None) => { missing("read_dir", &key); return Err(not_found()); }
                };
                if added {
                    mark_fallback_used();
                    if let Some(o) = recording_overlay() { o.index.lock().unwrap().dirs.insert(key.clone(), list.clone()); }
                } else if crate::okstrict::converting() && is_mods_key(&key) {
                    // A listing the library's own records answered, with nothing added from the tree: it used to be
                    // left out of the card's pack, and the guard above then refuses the library's copy to the card's
                    // own open -- so the card fails with `GAMEFS read_dir mods/<shared mod>` and draws nothing, while
                    // the conversion reports it as made (2026-12-17, every freshly converted card that uses a shared
                    // mod folder: `mods/betterpenetration`). What a conversion read, the card it writes must carry.
                    if let Some(o) = recording_overlay() { o.index.lock().unwrap().dirs.insert(key.clone(), list.clone()); }
                }
                // An original card's open: only the archives it needs (NarrowMods).
                // No enumerated metadata: this listing is the library's record, merged and filtered, so it does not
                // line up with any real directory's entries and those paths answer from the gateway anyway.
                (match narrow_mods().filter(|_| is_mods_key(&key)) {
                    Some(view) => list.into_iter().filter(|(name, dir)| view.visible(&format!("{key}/{}", name.to_ascii_lowercase()), *dir)).collect(),
                    None => list,
                }, Vec::new())
            }
        },
    };
    Ok(list.into_iter().enumerate()
        .map(|(i, (name, dir))| Ok(DirEntry { path: path.join(name), dir, enumerated: enumerated.get(i).cloned().flatten() }))
        .collect::<Vec<_>>().into_iter())
}

// ---------------------------------------------------------------- zipmods

pub enum Zip {
    Real(zip::ZipArchive<std::io::BufReader<std::fs::File>>, Option<(Sink, String)>),
    /// A recorded zipmod; entries without recorded content come from the real archive (fallback) when present.
    /// The flag marks the installation's archive: its entries yield to models this checkout has.
    Library(Arc<State>, String, ZipIndex, Option<(PathBuf, bool)>),
}

/// The overlay's record of the archive at `key`, with the entries it keeps for the same archive under another folder
/// (same file name, same entry names) added.
///
/// A card records a zipmod at the path it read it from, and two cards need not agree: a bred child's pack holds her
/// own entries at the library's `mods/Sideloader Modpack/<file>` while a parent's pack, converted when that archive
/// sat in `mods/` itself, holds the rest at `mods/<file>`. Keyed by path alone the two never meet, and her mother's
/// accessories (her hair among them) read nothing: 4 of 10 coverage pairs came out bald that way, with
/// "its archive is not on this machine" against an archive no machine needs to have (2026-11-27).
fn overlay_zip(o: &Overlay, key: &str) -> Option<ZipIndex> {
    let index = o.index.lock().unwrap();
    let mut own = index.zips.get(key).cloned();
    let name = key.rsplit('/').next()?;
    for (k, z) in index.zips.iter() {
        if k == key || k.rsplit('/').next() != Some(name) { continue; }
        match &mut own {
            Some(own) if own.names == z.names => { for (i, e) in &z.entries { own.entries.entry(*i).or_insert_with(|| e.clone()); } }
            Some(_) => {}
            none => *none = Some(z.clone()),
        }
    }
    own
}

/// The library's record of the archive at `key` under another folder: same file name and the same entries.
fn library_alias(st: &State, key: &str, own: Option<&ZipIndex>) -> Option<ZipIndex> {
    let name = key.rsplit('/').next()?;
    let index = st.index.lock().unwrap();
    index.zips.iter().find(|(k, z)| k.rsplit('/').next() == Some(name) && own.is_none_or(|o| o.names == z.names)).map(|(_, z)| z.clone())
}

/// **Offline work that is allowed to read the whole tree**: building the mods index, writing the shared lists,
/// converting a library or a card. Marked explicitly, by the command that does it, because the alternative -- "there
/// is no narrow view, so this must be a tool" -- is a guess, and guessing is how the walk kept coming back
/// (2026-12-17). Nested and panic-safe: the count, not a flag.
static OFFLINE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub fn offline_work() -> bool { OFFLINE.load(std::sync::atomic::Ordering::Relaxed) > 0 }
pub struct OfflineWork;
impl OfflineWork {
    pub fn begin() -> OfflineWork { OFFLINE.fetch_add(1, std::sync::atomic::Ordering::Relaxed); OfflineWork }
}
impl Drop for OfflineWork { fn drop(&mut self) { OFFLINE.fetch_sub(1, std::sync::atomic::Ordering::Relaxed); } }

/// Archives this card's open really read, and the ones it was refused. Reset when the next card starts.
static OPENED: Mutex<Option<(std::collections::BTreeSet<String>, std::collections::BTreeSet<String>)>> = Mutex::new(None);
/// `(archives really opened, archives refused)` of the open that has just run.
pub fn archives_opened() -> (usize, usize) {
    let slot = OPENED.lock().unwrap_or_else(|e| e.into_inner());
    slot.as_ref().map(|(o, r)| (o.len(), r.len())).unwrap_or((0, 0))
}
pub fn begin_card_archives() {
    let mut slot = OPENED.lock().unwrap_or_else(|e| e.into_inner());
    let (o, r) = slot.get_or_insert_with(Default::default);
    o.clear();
    r.clear();
}

/// Every archive this process was refused, **never reset**. `OPENED` above is cleared whenever the next card starts,
/// so a test that asserts "the refusal was counted" is racing every other test in the binary that opens a card: the
/// gate test failed twice on 2026-12-17 on that one assertion and passed alone both times, which read like "the
/// change under test broke the gate" and cost a round of looking for it in the wrong place. The per-card sets are
/// what an open reports; this counter is what a test can stand on.
static REFUSED_EVER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub fn refusals_ever() -> u64 { REFUSED_EVER.load(std::sync::atomic::Ordering::Relaxed) }

/// **May this archive really be opened right now?**
///
/// While a card is being opened, only three kinds may: the ones the narrow view shows (what the card names), the
/// ones beside the card, and the library's own `mods/` (the shared mods). Everything else is treated as not being
/// there -- the card opens with that part missing, which is the user's rule, instead of the open reading its way
/// through an installation's whole `mods/` (「不管怎樣都不能掃整棵mods才對」, 2026-12-17).
///
/// **No view is a refusal, not a pass.** `narrow_allows_archive`, one layer up, lets an unviewed open through, and
/// that is how the walk came back a third time the same night: `collect_zipmods` lists the tree itself and the reads
/// never touch the view's listing gate at all (`OK_FILE_LOG`'s `root=-` lines). Offline work says so with
/// `OfflineWork::begin`.
/// The decision alone, with nothing counted or said (`may_really_open` does that; `refuses_archive_now` asks).
fn really_open_admits(path: &Path) -> bool {
    if PHYSICAL_INDEX_READ.with(std::cell::Cell::get) || offline_work() || !crate::oklib::card_open_in_progress() { return true; }
    let norm = normalize(path);
    let lower = norm.to_ascii_lowercase();
    let name = lower.rsplit('/').next().unwrap_or(&lower);
    if !(name.ends_with(".zipmod") || name.ends_with(".zip")) { return true; }
    let Some((_, rest)) = lower.split_once("/mods/") else { return true };
    // The card's own: what it names (the view), what lies beside it, the single archives mounted for it.
    if narrow_mods().is_some_and(|v| v.visible(&format!("mods/{rest}"), false)) { return true; }
    let fallback = FALLBACK.read().unwrap_or_else(|e| e.into_inner());
    if fallback.iter().any(|f| (f.loose_mods && !f.root.as_os_str().is_empty()
            && lower.starts_with(&normalize(&f.root).to_ascii_lowercase()))
        || f.files.iter().any(|p| normalize(p).eq_ignore_ascii_case(&norm))) { return true; }
    drop(fallback);
    // The shared mods: the library's own mods folder, which every card may read.
    if let Some(lib) = crate::oklib::active_dir() {
        if lower.starts_with(&format!("{}/mods/", normalize(&lib).to_ascii_lowercase())) { return true; }
    }
    false
}
fn may_really_open(path: &Path) -> bool {
    if really_open_admits(path) { return true; }
    let norm = normalize(path);
    let mut slot = OPENED.lock().unwrap_or_else(|e| e.into_inner());
    let first = slot.get_or_insert_with(Default::default).1.insert(norm.clone());
    drop(slot);
    REFUSED_EVER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if first {
        let bt = std::backtrace::Backtrace::force_capture().to_string();
        let who: Vec<&str> = bt.lines().map(str::trim)
            .filter(|l| l.contains("ok_extract::") && !l.contains("gamefs::") && !l.contains("may_really_open"))
            .take(4).collect();
        crate::profile::line(format!("ok-extract: not read, this card's open does not name it: {norm}\n  asked for by:\n  {}",
            who.join("\n  ")));
    }
    false
}

pub fn open_zip<P: AsRef<Path>>(path: P) -> Option<Zip> {let _spot=crate::profile::spot("open_zip");
    note_access(path.as_ref());
    crate::mods::tree_trace_zip(path.as_ref());
    let path = path.as_ref();
    if !narrow_allows_archive(path) { return None; }
    let open_real = |path: &Path, rec: Option<(Sink, String)>| -> Option<Zip> {
        if !may_really_open(path) { return None; }
        note_real_open("zip", path);
        let file = std::fs::File::open(path).ok()?;
        let mut zip = zip::ZipArchive::new(std::io::BufReader::new(file)).ok()?;
        if let Some((sink, key)) = &rec {
            sink.with(|index| if !index.zips.contains_key(key) {
                let mut names = Vec::with_capacity(zip.len());
                for i in 0..zip.len() {
                    names.push(match zip.by_index_raw(i) {
                        Ok(f) => (f.name().to_owned(), f.size(), f.crc32(), f.is_dir()),
                        Err(_) => (String::new(), 0, 0, false),
                    });
                }
                index.zips.insert(key.clone(), ZipIndex { names, entries: BTreeMap::new() });
            });
        }
        Some(Zip::Real(zip, rec))
    };
    let Some(st) = state() else { return open_real(path, None); };
    let Some(key) = logical(&st, path) else { return open_real(path, None); };
    match st.mode {
        Mode::Record => open_real(path, Some((Sink::State(st), key))),
        Mode::Replay => {
            // Library entries, completed by the overlay's (an OK card's pack, or what was read for one).
            let library = st.index.lock().unwrap().zips.get(&key).cloned();
            let overlaid = replay_overlay().and_then(|o| overlay_zip(&o, &key));
            let has_overlay = overlaid.is_some();
            // An OK card's open: a third-party archive from its own pack, with the library's shared entries (list
            // bundles, a shared bundle in it) (okstrict.rs). Sealing reads the library's and copies what is read.
            // (converting: an archive the library does not record is the zipmods', below)
            let converting = crate::okstrict::converting();
            if is_mods_key(&key) && crate::okstrict::active().is_some() && !crate::okstrict::library_zip(&key) && !(converting && library.is_none()) {
                // A zipmod the card named was made reachable at mods/<file name> while it was converted; the library
                // records the same archive at its own path (sealing copies its entries from there).
                let library = library.or_else(|| if crate::okstrict::completing() { library_alias(&st, &key, overlaid.as_ref()) } else { None });
                let index = match (overlaid, library) {
                    (own, Some(lib)) if crate::okstrict::complete(|a| { a.index.zips.entry(key.clone()).or_insert_with(|| ZipIndex { names: lib.names.clone(), entries: BTreeMap::new() }); }) => {
                        let mut index = lib;
                        if let Some(own) = own { index.entries.extend(own.entries); }
                        index
                    }
                    (Some(mut own), lib) => {
                        for (i, e) in lib.map(|l| l.entries).unwrap_or_default() {
                            if !own.entries.contains_key(&i) && own.names.get(i).is_some_and(|n| crate::okstrict::library_entry(&key, &n.0)) { own.entries.insert(i, e); }
                        }
                        own
                    }
                    (None, _) => { missing("zip", &key); return None; }
                };
                // Converting: entries the library never converted come from the zipmod (recorded).
                let real = if converting { fallback_source(&key, Some(false)).map(|(p, _, installation)| (p, installation)) } else { None };
                return Some(Zip::Library(st, key, index, real));
            }
            let found = match (library, overlaid) {
                (Some(mut index), Some(extra)) => { index.entries.extend(extra.entries); Some(index) }
                (a, b) => a.or(b),
            };
            let real = || fallback_source(&key, Some(false)).map(|(p, _, installation)| (p, installation));
            match found {
                Some(index) => {
                    let real = real();
                    if !has_overlay && zip_lacks_models(&st, &key) {
                        if let Some((ref real_path, _)) = real {
                            if !real_zip_matches_recorded(&index.names, real_path) {
                                return open_real(real_path, recording_overlay().map(|o| (Sink::Overlay(o), key)));
                            }
                        }
                    }
                    Some(Zip::Library(st, key, index, real))
                }
                None => match real() {
                    Some((real, _)) => open_real(&real, recording_overlay().map(|o| (Sink::Overlay(o), key))),
                    None => { missing("zip", &key); None }
                },
            }
        }
    }
}

pub struct ZipEntry<'a> {
    name: String,
    size: u64,
    crc: u32,
    dir: bool,
    source: ZipSource<'a>,
}
enum ZipSource<'a> {
    Real(zip::read::ZipFile<'a>, Option<(Sink, String, usize)>),
    Library(Option<io::Cursor<Vec<u8>>>, Arc<State>, Label<'a>),
    /// A recorded zipmod's entry whose content comes from the real archive: inflated on the first read, so walking
    /// an archive's entries for their names (manifest, suffix and list scans) no longer inflates every entry.
    Pending(PendingEntry<'a>, Arc<State>, Label<'a>),
    /// An entry the library itself holds: **copied out of the index map or the mounted pack on the first read**, for
    /// the same reason as `Pending` — those same scans walk every zipmod's entries for their names, and copying each
    /// one as the entry was opened is where most of an open's 3.2 GiB of copying came from (2026-11-18).
    Recorded(Entry, Arc<State>, Label<'a>),
}

/// A library entry's `zip|entry` label, made when a gap is reported (opening an entry is mostly a walk over names).
#[derive(Clone, Copy)]
struct Label<'a> { key: &'a str, name: &'a str }

impl Label<'_> {
    fn text(&self) -> String { format!("{}|{}", self.key, self.name.replace('\\', "/").to_ascii_lowercase()) }
}

/// (`names`: the archive's entry list for a recording, copied when the entry is loaded.)
struct PendingEntry<'a> { real: &'a Path, name: &'a str, key: &'a str, index: usize, names: Option<&'a [(String, u64, u32, bool)]> }

impl PendingEntry<'_> {
    fn load(&self) -> Option<Vec<u8>> {
        // The library had the archive's entry list but not this entry's bytes, so the real archive is opened for
        // it: that is a real read of whichever tree holds it, and the point of `note_real_open`.
        note_real_open("entry", self.real);
        let bytes = std::fs::File::open(&self.real).ok()
            .and_then(|f| zip::ZipArchive::new(std::io::BufReader::new(f)).ok())
            .and_then(|mut z| { let mut f = z.by_name(self.name).ok()?; let mut v = Vec::with_capacity(f.size() as usize); f.read_to_end(&mut v).ok()?; Some(v) })?;
        mark_fallback_used();
        if let (Some(o), Some(names)) = (recording_overlay(), self.names.as_ref()) {
            let entry = content_entry(Path::new(self.name), &bytes);
            o.index.lock().unwrap().zips.entry(self.key.to_owned()).or_insert_with(|| ZipIndex { names: names.to_vec(), entries: BTreeMap::new() }).entries.insert(self.index, entry);
        }
        Some(bytes)
    }
}

impl Zip {
    pub fn len(&self) -> usize {
        match self { Zip::Real(z, _) => z.len(), Zip::Library(_, _, i, _) => i.names.len() }
    }
    pub fn is_empty(&self) -> bool { self.len() == 0 }
    pub fn file_names(&self) -> Vec<String> {
        match self {
            Zip::Real(z, _) => z.file_names().map(str::to_owned).collect(),
            Zip::Library(_, _, i, _) => i.names.iter().map(|n| n.0.clone()).collect(),
        }
    }
    pub fn index_for_name(&self, name: &str) -> Option<usize> {
        match self {
            Zip::Real(z, _) => z.index_for_name(name),
            Zip::Library(_, _, i, _) => i.names.iter().position(|n| n.0 == name),
        }
    }
    /// (offset, length) of entry `i`'s bytes in the archive file when the entry is stored uncompressed in a real
    /// archive read without recording: such an entry can be mapped instead of read.
    pub fn stored_range(&mut self, i: usize) -> Option<(u64, u64)> {
        let Zip::Real(z, None) = self else { return None };
        let f = z.by_index_raw(i).ok()?;
        (f.compression() == zip::CompressionMethod::Stored && f.compressed_size() == f.size()).then(|| (f.data_start(), f.size()))
    }

    /// A deflated entry of a real archive: (archive path is the caller's; data start, compressed size, size, crc32).
    pub fn deflated_range(&mut self, i: usize) -> Option<(u64, u64, u64, u32)> {
        let Zip::Real(z, _) = self else { return None };
        let f = z.by_index_raw(i).ok()?;
        (f.compression() == zip::CompressionMethod::Deflated).then(|| (f.data_start(), f.compressed_size(), f.size(), f.crc32()))
    }

    /// Entry `i` was read whole in parts (`Read::read`, which logs nothing): a recording logs it as `read_to_end` does.
    pub fn note_read(&self, i: usize, bytes: &[u8]) {
        if let Zip::Real(_, Some((sink, key))) = self {
            let entry = if crate::oklib::is_unity_bundle(bytes) { Entry::Model(crate::oklib::content_id(bytes), bytes.len() as u64) } else { Entry::Data(bytes.to_vec()) };
            sink.with(|index| if let Some(z) = index.zips.get_mut(key) { z.entries.insert(i, entry); });
        }
    }

    pub fn by_index(&mut self, i: usize) -> zip::result::ZipResult<ZipEntry<'_>> {
        match self {
            Zip::Real(z, rec) => {
                let rec = rec.as_ref().map(|(sink, key)| (sink.clone(), key.clone(), i));
                let f = z.by_index(i)?;
                Ok(ZipEntry { name: f.name().to_owned(), size: f.size(), crc: f.crc32(), dir: f.is_dir(), source: ZipSource::Real(f, rec) })
            }
            Zip::Library(st, key, index, real) => {
                let (key, index, real): (&String, &ZipIndex, &Option<(PathBuf, bool)>) = (key, index, real);
                let (entry_name, size, crc, dir) = index.names.get(i).map(|n| (n.0.as_str(), n.1, n.2, n.3)).ok_or(zip::result::ZipError::FileNotFound)?;
                let name = entry_name.to_owned();
                // A zipmod of the card itself is read from the real archive even when the library knows the entry's model:
                // the library may hold only some queries of a model it never converted, and the card's pack records the rest.
                let recorded = index.entries.get(&i);
                // A card being sealed (okstrict.rs) takes the third-party entries it reads into its pack.
                if let Some(e) = recorded.filter(|_| is_mods_key(key) && crate::okstrict::active().is_some() && !crate::okstrict::library_entry(key, &name)) {
                    let own = replay_overlay().is_some_and(|o| o.index.lock().unwrap().zips.get(key.as_str()).is_some_and(|z| z.entries.contains_key(&i)));
                    if !own {
                        crate::okstrict::complete(|a| { a.index.zips.entry(key.clone()).or_insert_with(|| ZipIndex { names: index.names.clone(), entries: BTreeMap::new() }).entries.insert(i, portable(e)); });
                    }
                }
                // The installation's archive only fills in: a model this checkout has (the base library's shared
                // resources, a mounted pack) answers first, a model that is not here comes from the real entry.
                let use_real = match real {
                    Some((_, true)) => !recorded.is_some_and(|e| e.is_data() || matches!(e, Entry::Model(id, _) if crate::oklib::has_model(id))),
                    Some((_, false)) => !recorded.is_some_and(Entry::is_data),
                    None => false,
                };
                // A recorded model that is not in this checkout (a third-party zipmod's) with no real archive still reads
                // as its token: the item catalog scan walks every zipmod's bundles, and only a query a session really
                // makes on that model is a gap (it names the model, which `zips_with_model` turns into the zipmod).
                // **Not copied here**: `entry_serves` says whether the library can serve the entry without copying
                // it, and the bytes are copied on the first read (`ZipSource::Recorded`). Walking an archive's
                // entries for their names — which the manifest, suffix and list scans do over every zipmod — used
                // to copy every entry's bytes: measured 2026-11-18, one card open copied 3.2–3.3 GiB out of its
                // sources in about 200 000 reads, most of it entries nobody then read (`thb_mods01/*.png` and the
                // other modpack thumbnails, walked to find one `manifest.xml`). Same reason as `Pending` below.
                let served = if use_real { None } else { recorded.filter(|e| entry_serves(e)) };
                let label = Label { key, name: entry_name };
                if served.is_none() && !dir {
                    // Not converted (character-specific): the real archive's entry, read when the entry is read.
                    if let Some((path, _)) = real.as_ref().filter(|_| use_real) {
                        let pending = PendingEntry { real: path, name: entry_name, key, index: i,
                            names: recording_overlay().map(|_| index.names.as_slice()) };
                        return Ok(ZipEntry { name, size, crc, dir, source: ZipSource::Pending(pending, st.clone(), label) });
                    }
                }
                Ok(ZipEntry { name, size, crc, dir, source: match served {
                    Some(entry) if !eager_zip_entry() => ZipSource::Recorded(entry.clone(), st.clone(), label),
                    // Nothing the library serves: `Library(None)` reports the gap when the entry is read.
                    served => ZipSource::Library(served.and_then(entry_bytes).map(io::Cursor::new), st.clone(), label),
                } })
            }
        }
    }
    pub fn by_name(&mut self, name: &str) -> zip::result::ZipResult<ZipEntry<'_>> {
        let i = self.index_for_name(name).ok_or(zip::result::ZipError::FileNotFound)?;
        self.by_index(i)
    }
}

impl ZipEntry<'_> {
    pub fn name(&self) -> &str { &self.name }
    pub fn size(&self) -> u64 { self.size }
    pub fn crc32(&self) -> u32 { self.crc }
    pub fn is_dir(&self) -> bool { self.dir }
    pub fn is_file(&self) -> bool { !self.dir }
}

impl ZipEntry<'_> {
    /// Turns a pending real-archive entry, or one the library holds, into its bytes (or a missing entry). This is
    /// the first read of the entry: everything before it was a walk over names.
    fn resolve_pending(&mut self) {
        match &self.source {
            ZipSource::Pending(p, st, label) => {
                let data = p.load().map(io::Cursor::new);
                self.source = ZipSource::Library(data, st.clone(), *label);
            }
            ZipSource::Recorded(entry, st, label) => {
                let data = entry_bytes(entry).map(io::Cursor::new);
                self.source = ZipSource::Library(data, st.clone(), *label);
            }
            _ => {}
        }
    }
}

impl Read for ZipEntry<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match &mut self.source {
            // Partial reads (header probes) are not logged; replay of a
            // partial read without recorded content is a reported gap.
            ZipSource::Real(f, _) => f.read(buf),
            ZipSource::Library(Some(c), _, _) => c.read(buf),
            ZipSource::Library(None, _, label) => { missing("zip-entry", &label.text()); Err(not_found()) }
            ZipSource::Pending(..) | ZipSource::Recorded(..) => { self.resolve_pending(); self.read(buf) }
        }
    }
    fn read_to_end(&mut self, out: &mut Vec<u8>) -> io::Result<usize> {
        match &mut self.source {
            ZipSource::Real(f, rec) => {
                let start = out.len();
                let n = f.read_to_end(out)?;
                if let Some((sink, key, i)) = rec.take() {
                    let bytes = &out[start..];
                    let entry = if crate::oklib::is_unity_bundle(bytes) { Entry::Model(crate::oklib::content_id(bytes), bytes.len() as u64) } else { Entry::Data(bytes.to_vec()) };
                    sink.with(|index| if let Some(z) = index.zips.get_mut(&key) { z.entries.insert(i, entry); });
                }
                Ok(n)
            }
            ZipSource::Library(Some(c), _, _) => c.read_to_end(out),
            ZipSource::Library(None, _, label) => { missing("zip-entry", &label.text()); Err(not_found()) }
            ZipSource::Pending(..) | ZipSource::Recorded(..) => {
                self.resolve_pending();
                // The loaded entry itself when nothing was read yet (not a second copy of it).
                if let ZipSource::Library(Some(c), _, _) = &mut self.source {
                    if out.is_empty() && c.position() == 0 { *out = std::mem::take(c.get_mut()); return Ok(out.len()); }
                }
                self.read_to_end(out)
            }
        }
    }    fn read_to_string(&mut self, out: &mut String) -> io::Result<usize> {
        let mut bytes = Vec::new();
        let n = self.read_to_end(&mut bytes)?;
        out.push_str(std::str::from_utf8(&bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?);
        Ok(n)
    }
}

/// Value derived from the game tree under `dir`, built once per library activation and fallback set. Library sessions
/// read a recorded tree that cannot change while it is active, and the derived caches of a real installation (SQL,
/// `.ok_*` files) do not apply to it; without this every card rebuilt mod catalogs and override indexes from all
/// recorded zips. Outside a library session `build` runs as before.
pub fn library_memo<T: Clone + Send + Sync + 'static>(what: &str, dir: &Path, build: impl FnOnce() -> T) -> T {
    type Slot = (String, Arc<dyn std::any::Any + Send + Sync>);
    static MEMO: Mutex<Vec<Slot>> = Mutex::new(Vec::new());
    let Some(st) = state().filter(|st| st.mode == Mode::Replay) else { return build() };
    let n = normalize(dir);
    if n != st.root && !n.starts_with(&format!("{}/", st.root)) { return build(); }
    // An OK card's strict open derives nothing from the library's mods tree (okstrict.rs): an earlier open's value
    // must not stand in for the gap.
    if crate::okstrict::active().is_some() && logical(&st, dir).is_none_or(|k| is_mods_key(&k)) { return build(); }
    let key = format!("{what}\n{n}\n{}", fallback_identity());
    if let Some(hit) = MEMO.lock().unwrap().iter().find(|(k, _)| *k == key).and_then(|(_, v)| v.downcast_ref::<T>().cloned()) { return hit; }
    let value = build();
    let mut memo = MEMO.lock().unwrap();
    if memo.len() >= 32 { memo.remove(0); }
    memo.push((key, Arc::new(value.clone())));
    value
}

/// Value derived from one archive the active library recorded (its content cannot change while the library is
/// active), built once. Archives the library does not record — a card's own zipmods served through the fallback —
/// and every archive outside a library session are built each time.
/// Bumped whenever the fallback or the overlay changes (see `library_zip_memo`).
static FALLBACK_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Whether a recorded archive has a bundle whose model is not in this checkout's library (remembered per archive).
fn zip_lacks_models(st: &State, key: &str) -> bool {
    static LACKS: std::sync::OnceLock<Mutex<std::collections::HashMap<String, bool>>> = std::sync::OnceLock::new();
    let memo = LACKS.get_or_init(Default::default);
    let memo_key = format!("{}\n{key}", st.root);
    if let Some(v) = memo.lock().unwrap().get(&memo_key) { return *v; }
    let dir = PathBuf::from(&st.root);
    // One listing of the library's models, not a `model_file(..).is_file()` per model entry: this question is asked
    // of every recorded archive (`held_zip_names` asks it of all ~7300 at once) and its answer is memoized below for
    // the life of the process anyway (§十五 of Docs/CARD_OPEN_PERF_20261117.md).
    let present = (!eager_tree_stat()).then(|| crate::oklib::models_present(&dir));
    let held = |id: &crate::oklib::Id| match &present {
        Some(present) => present.contains(id),
        None => crate::oklib::model_file(&dir, id).is_file(),
    };
    let lacks = st.index.lock().unwrap().zips.get(key).is_some_and(|z| {
        if z.entries.values().any(|e| matches!(e, Entry::Model(id, _) if !held(id))) {
            return true;
        }
        let has_unity3d = z.names.iter().any(|(n, _, _, is_dir)| !*is_dir && n.to_ascii_lowercase().ends_with(".unity3d"));
        let has_held_model = z.entries.values().any(|e| matches!(e, Entry::Model(id, _) if held(id)));
        has_unity3d && !has_held_model
    });
    memo.lock().unwrap().insert(memo_key, lacks);
    lacks
}

pub fn library_zip_memo<T: Clone + Send + Sync + 'static>(what: &str, zip: &Path, build: impl FnOnce() -> T) -> T {
    type Slot = Arc<dyn std::any::Any + Send + Sync>;
    static MEMO: std::sync::OnceLock<Mutex<std::collections::HashMap<String, Slot>>> = std::sync::OnceLock::new();
    let Some(st) = state().filter(|st| st.mode == Mode::Replay) else { return build() };
    let Some(key) = logical(&st, zip) else { return build() };
    if !st.index.lock().unwrap().zips.contains_key(&key) { return build(); }
    // A recorded archive whose models this checkout lacks is served by whatever the fallback holds (the real
    // zipmod, or nothing), and a card being recorded must read it again: its values last one fallback generation.
    // (and, cards opening at once each with their own pack, on the pack serving it)
    // An OK card's strict open reads a third-party archive from its own pack (okstrict.rs): values last that pack; a
    // card being sealed reads it again, so what it reads is copied into the card.
    let own = crate::okstrict::active().is_some() && !crate::okstrict::library_zip(&key);
    if own && crate::okstrict::complete(|_| {}) { return build(); }
    // Every `what` above is a function of the archive alone (its names, manifests, GUIDs, StripAll list, catalogue,
    // ramps), so an archive whose models this checkout lacks only needs the file the fallback serves it from in its
    // key, not the whole fallback generation. With the generation, each new original card invalidated all of them:
    // this checkout lacks the models of ~3900 recorded archives, which the three whole-tree walks of an open
    // (strip_all, override index, GUID index) then read again, ~11700 zip opens and ~1 s of every open, although the
    // same real file (or none at all) served them. The sealing case (`own`) keeps the generation.
    // Only outside a strict open. The reason was that this memo had no gap guard; it has one now (below, 2026-11-16),
    // so on 2026-11-17 this hold-out was removed and measured: **it buys nothing, so it was put back.** Five OK cards
    // in one process took 1498 open_zip calls with the sharing, 1503 without (noise), and the 35 `--fresh-dump`
    // dumps were identical either way. The switch was live — the same build on two original cards gives 38094 vs
    // 52645 calls — so the zero is real, not a dead switch. The reason is by design: an OK card is self-contained,
    // so nearly every archive it reads comes from its own pack, which is the `own` branch above and keeps the
    // generation regardless. Only archives the library records could be shared, and an OK card's open barely reads
    // any. **So do not retry this**: sharing values between two strict opens is what the pack identity in the key
    // prevents (花火 2026-11-12, alice 2026-11-16), and there is no measured gain to pay for that risk.
    // OK_COARSE_ZIP_MEMO=1: the whole fallback generation in the key again (to compare with the per-archive one).
    let generation = if own || coarse_zip_memo() || crate::okstrict::active().is_some() { format!("{}|{}", fallback_generation(), crate::oklib::mounted_pack_identity()) }
        // The mounted pack only decides this archive when the overlay records it (open_zip completes the library's
        // entries with the overlay's); for an original card, whose "pack" identity is just its zipmod fallback, it
        // changed with every card and shared nothing.
        else if zip_lacks_models(&st, &key) {
            let overlaid = replay_overlay().is_some_and(|o| o.index.lock().unwrap().zips.contains_key(&key));
            format!("{}|{}", fallback_serving_id(&key), if overlaid { crate::oklib::mounted_pack_identity() } else { String::new() })
        }
        else { String::new() };
    let key = format!("{what}\n{}\n{key}\n{generation}", st.root);
    let memo = MEMO.get_or_init(Default::default);
    if let Some(hit) = memo.lock().unwrap().get(&key).and_then(|v| v.downcast_ref::<T>().cloned()) { return hit; }
    let gaps = crate::okstrict::gaps_on_thread();
    let value = build();
    // A value built while a strict open met a gap is a stand-in (as entries::pack_memo, mods ZIP_AB_CACHE): kept, the
    // next open of a card reused what a failed remake could not read (alice's hibari/klee, 2026-11-16).
    if crate::okstrict::gaps_on_thread() != gaps { return value; }
    memo.lock().unwrap().insert(key, Arc::new(value.clone()));
    value
}

/// For each path, whether the active (replaying) library records that archive. A recorded archive's content cannot
/// change while the library is active; the others (a mounted card pack's own zipmods) are what a view adds.
pub fn library_records_zips(paths: &[PathBuf]) -> Vec<bool> {
    let Some(st) = state().filter(|st| st.mode == Mode::Replay) else { return vec![false; paths.len()] };
    let keys: Vec<Option<String>> = {
        let index = st.index.lock().unwrap();
        paths.iter().map(|p| logical(&st, p).filter(|k| index.zips.contains_key(k))).collect()
    };
    let overlay = replay_overlay();
    keys.into_iter().map(|k| {
        let Some(k) = k else { return false };
        if zip_lacks_models(&st, &k) && !overlay.as_ref().is_some_and(|o| o.index.lock().unwrap().zips.contains_key(&k)) {
            if let Some(exact) = exact_fallback_file(&k) {
                let names = st.index.lock().unwrap().zips.get(&k).map(|z| z.names.clone()).unwrap_or_default();
                if !real_zip_matches_recorded(&names, &exact) {
                    return false;
                }
            }
        }
        true
    }).collect()
}

/// Whether `path` is a recorded non-shared zipmod in the replaying library whose models are absent from this checkout
/// and which has no exact file in the active fallback or card-pack overlay.
pub fn library_zip_unbacked(path: &Path) -> bool {
    let Some(st) = state().filter(|st| st.mode == Mode::Replay) else { return false };
    let Some(k) = logical(&st, path) else { return false };
    let in_lib = st.index.lock().unwrap().zips.contains_key(&k);
    if !in_lib { return false; }
    if !zip_lacks_models(&st, &k) { return false; }
    if replay_overlay().is_some_and(|o| o.index.lock().unwrap().zips.contains_key(&k)) { return false; }
    exact_fallback_file(&k).is_none()
}

pub fn library_zips_unbacked(paths: &[PathBuf]) -> Vec<bool> {
    let Some(st) = state().filter(|st| st.mode == Mode::Replay) else { return vec![false; paths.len()] };
    let keys: Vec<Option<String>> = {
        let index = st.index.lock().unwrap();
        paths.iter().map(|p| logical(&st, p).filter(|k| index.zips.contains_key(k))).collect()
    };
    let overlay = replay_overlay();
    keys.into_iter().map(|k| {
        let Some(k) = k else { return false };
        zip_lacks_models(&st, &k)
            && !overlay.as_ref().is_some_and(|o| o.index.lock().unwrap().zips.contains_key(&k))
            && exact_fallback_file(&k).is_none()
    }).collect()
}

/// Value derived from one zipmod, built once per archive generation: an archive the active library records by its
/// logical key (`library_zip_memo`), any other archive (a game folder's mods, a card's own zipmods) by its path,
/// size and modification time. Mods-tree scans (manifests, GUIDs, overrides) then read only the archives that are
/// new or changed instead of all ~7000 on every card whose zip list differs.
pub fn zip_memo<T: Clone + Send + Sync + 'static>(what: &str, zip: &Path, build: impl FnOnce() -> T) -> T {
    // **A refusal is this moment's, not the archive's.** While an original card opens, every archive its view does
    // not name is refused (`refuses_archive_now`), and the memo below is keyed by the archive alone -- so whatever was
    // worked out then remembered those archives as unreadable for the rest of the process. A StripAll list computed by
    // the maker's background job during an open left all 91 of the installation's StripAll ids out of every later
    // open (`mods::migration_tests::the_background_strip_all_list_keeps_nothing_an_original_card_open_hid`,
    // 2026-12-21). Built and handed back, not remembered: the answer this time is the same "could not be read".
    if refuses_archive_now(zip) { return build(); }
    // Separate index reads from answers cached while a card's narrow view may have refused an archive.
    let physical = PHYSICAL_INDEX_READ.with(std::cell::Cell::get);
    if let Some(st) = state().filter(|st| st.mode == Mode::Replay) {
        if let Some(key) = logical(&st, zip) {
            if st.index.lock().unwrap().zips.contains_key(&key) { return library_zip_memo(what, zip, build); }
        }
    }
    type Slot = Arc<dyn std::any::Any + Send + Sync>;
    static MEMO: std::sync::OnceLock<Mutex<std::collections::HashMap<String, Slot>>> = std::sync::OnceLock::new();
    let Ok(meta) = metadata(zip) else { return build() };
    let Some(time) = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()) else { return build() };
    let key = format!("{what}\n{physical}\n{}\n{}\n{}", normalize(zip), meta.len(), time.as_nanos());
    let memo = MEMO.get_or_init(Default::default);
    if let Some(hit) = memo.lock().unwrap().get(&key).and_then(|v| v.downcast_ref::<T>().cloned()) { return hit; }
    let value = build();
    let mut memo = memo.lock().unwrap();
    // Bounded: a few derived values per installed zipmod; a much larger map means many trees or generations.
    if memo.len() >= 200_000 { memo.clear(); }
    memo.insert(key, Arc::new(value.clone()));
    value
}

/// Logical keys of the recorded zips that hold an entry with this model.
pub fn zips_with_model(id: &crate::oklib::Id) -> Vec<String> {
    let Some(st) = state() else { return Vec::new() };
    let index = st.index.lock().unwrap();
    index.zips.iter().filter(|(_, z)| z.entries.values().any(|e| matches!(e, Entry::Model(m, _) if m == id))).map(|(k, _)| k.clone()).collect()
}

/// Lower-case file names of the zipmods the library records.
/// File names of the zipmods the library holds: recorded, and every bundle entry's model in this checkout
/// (a recorded third-party zipmod whose models stay out of version control is not held).
pub fn recorded_zip_names() -> std::collections::HashSet<String> {
    state().map(|st| st.index.lock().unwrap().zips.iter()
        .filter(|(_, z)| z.entries.values().all(|e| !matches!(e, Entry::Model(id, _) if !crate::oklib::has_model(id))))
        .filter_map(|(k, _)| k.rsplit('/').next().map(str::to_owned)).collect()).unwrap_or_default()
}

/// Converter labels (`path` or `zip|entry`) of every observed source with this model id.
pub fn labels_for_model(id: &crate::oklib::Id) -> Vec<String> {
    let Some(st) = state() else { return Vec::new() };
    let index = st.index.lock().unwrap();
    let mut out = Vec::new();
    for (k, e) in &index.files { if matches!(e, Entry::Model(m, _) if m == id) { out.push(k.clone()); } }
    for (zip, z) in &index.zips {
        for (i, e) in &z.entries {
            if matches!(e, Entry::Model(m, _) if m == id) { if let Some(n) = z.names.get(*i) { out.push(format!("{zip}|{}", n.0.replace('\\', "/").to_ascii_lowercase())); } }
        }
    }
    out
}

/// `labels_for_model` for every model at once (one pass over the index).
pub fn model_labels() -> std::collections::HashMap<crate::oklib::Id, Vec<String>> {
    let mut out: std::collections::HashMap<crate::oklib::Id, Vec<String>> = Default::default();
    let Some(st) = state() else { return out };
    let index = st.index.lock().unwrap();
    for (k, e) in &index.files { if let Entry::Model(m, _) = e { out.entry(*m).or_default().push(k.clone()); } }
    for (zip, z) in &index.zips {
        for (i, e) in &z.entries {
            if let (Entry::Model(m, _), Some(n)) = (e, z.names.get(*i)) {
                out.entry(*m).or_default().push(format!("{zip}|{}", n.0.replace('\\', "/").to_ascii_lowercase()));
            }
        }
    }
    out
}

/// (kind, extension, count, bytes) over files and zip entries.
/// Every record of the mounted index, one line each with the sha256 of its serialized value: `F name`, `D dir`,
/// `ZN zip` (its name table), `ZE zip index`. Two dumps diffed show which records an operation added, changed or
/// removed (oklib.rs `dump_library`, 2026-12-01: proving a library addition left every earlier record as it was).
pub fn dump_lines() -> Vec<String> {
    use sha2::Digest;
    let Some(st) = state() else { return Vec::new(); };
    let index = st.index.lock().unwrap();
    let digest = |v: &dyn erased::Ser| { let mut h = sha2::Sha256::new(); h.update(v.bytes()); crate::oklib::id_hex_any(&h.finalize()) };
    let mut out = Vec::new();
    for (k, e) in &index.files { out.push(format!("F\t{k}\t{}", digest(e))); }
    for (k, d) in &index.dirs { out.push(format!("D\t{k}\t{}", digest(d))); }
    for (k, z) in &index.zips {
        out.push(format!("ZN\t{k}\t{}", digest(&z.names)));
        for (i, e) in &z.entries { out.push(format!("ZE\t{k}\t{i}\t{}", digest(e))); }
    }
    out
}
mod erased {
    pub trait Ser { fn bytes(&self) -> Vec<u8>; }
    impl<T: serde::Serialize> Ser for T { fn bytes(&self) -> Vec<u8> { bincode::serialize(self).unwrap_or_default() } }
}

pub fn summary() -> Vec<(String, String, usize, usize)> {
    let Some(st) = state() else { return Vec::new(); };
    let index = st.index.lock().unwrap();
    let mut out: BTreeMap<(String, String), (usize, usize)> = BTreeMap::new();
    let mut add = |name: &str, entry: &Entry| {
        let ext = name.rsplit('/').next().and_then(|n| n.rsplit_once('.')).map(|(_, e)| e.to_owned()).unwrap_or_default();
        let (kind, size) = match entry {
            Entry::Missing => ("missing", 0), Entry::Dir => ("dir", 0), Entry::Present(_) => ("present", 0),
            Entry::Data(_) | Entry::Mapped(..) | Entry::Shared(_) => ("data", entry.data_len().unwrap_or(0)), Entry::Model(..) => ("model", 0),
        };
        let slot = out.entry((kind.to_owned(), ext)).or_default();
        slot.0 += 1; slot.1 += size;
    };
    for (k, e) in &index.files { add(k, e); }
    for z in index.zips.values() { for (i, e) in &z.entries { add(&z.names[*i].0.to_ascii_lowercase(), e); } }
    out.into_iter().map(|((k, e), (n, b))| (k, e, n, b)).collect()
}

/// Fold another library's observations (a converter shard) into the active index.
pub fn merge_index(other: &Path) -> Result<(), String> {
    let Some(st) = state() else { return Err("no active library".into()); };
    let Ok(bytes) = std::fs::read(index_path(other)) else { return Ok(()); };
    let raw = lz4_flex::block::decompress_size_prepended(&bytes).map_err(|e| e.to_string())?;
    let shard: Index = bincode::deserialize(&raw).map_err(|e| e.to_string())?;
    let mut index = st.index.lock().unwrap();
    for (key, entry) in shard.files {
        let keep = matches!((index.files.get(&key), &entry), (Some(Entry::Data(_) | Entry::Mapped(..) | Entry::Model(..)), Entry::Present(_) | Entry::Missing));
        if !keep { index.files.insert(key, entry); }
    }
    for (key, list) in shard.dirs { index.dirs.insert(key, list); }
    for (key, zip) in shard.zips {
        let slot = index.zips.entry(key).or_insert_with(|| ZipIndex { names: zip.names.clone(), entries: BTreeMap::new() });
        for (i, entry) in zip.entries { slot.entries.insert(i, entry); }
    }
    st.dirty.store(true, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

#[cfg(test)]
mod open_gate_tests {
    use std::io::Write;

    /// A small, valid zipmod to try to open, under `<root>/mods/`.
    fn decoy(root: &std::path::Path, name: &str) -> std::path::PathBuf {
        let dir = root.join("mods");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        zip.start_file("manifest.xml", zip::write::SimpleFileOptions::default()).unwrap();
        write!(zip, "<?xml version=\"1.0\"?><manifest schema-ver=\"1\"><guid>ok.test.gate</guid></manifest>").unwrap();
        zip.finish().unwrap();
        path
    }

    /// **With no narrow view at all, an open still may not read an archive it does not name** -- and neither may a
    /// worker thread of that open.
    ///
    /// `narrow_allows_archive`, one layer up, passes everything when the view is None, and that is how the whole-tree
    /// walk came back a third time in one night: `collect_zipmods` lists the installation itself, so those reads never
    /// meet the view's listing gate (`OK_FILE_LOG`'s `root=-` lines; 7,357 archives on one Koikatsu 1 card,
    /// 2026-12-17). The gate therefore sits at the one place that really opens a zipmod, and "no view" is a refusal.
    ///
    /// Reverse test: take `may_really_open` out of `open_real`, or let it return true when there is no view, and both
    /// halves of this go green again -- the archive opens.
    #[test]
    fn an_open_with_no_view_may_not_read_an_unnamed_archive() {
        // This stands in for an open (`test_card_open_guard` raises the process-wide "a card is opening" count, and
        // every archive no view names is refused while it is up), so it holds what a real open holds: the tests that
        // read their own temporary mods (`oklib::library_reads_of_no_open`) wait for it instead of being refused.
        let _as_an_open = crate::oklib::hold_original_open();
        let root = std::env::temp_dir().join(format!("ok-gate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let path = decoy(&root, "stranger.zipmod");
        let refused_before = super::refusals_ever();
        // Outside an open it is an ordinary file and opens.
        super::set_narrow_mods(None);
        assert!(super::open_zip(&path).is_some(), "with no card being opened, nothing is held back");

        let _open = crate::oklib::test_card_open_guard();
        assert!(super::open_zip(&path).is_none(),
            "a card's open must not read an archive it does not name, view or no view");
        let from_thread = { let p = path.clone(); std::thread::spawn(move || super::open_zip(&p).is_none()).join().unwrap() };
        assert!(from_thread, "the same holds in a worker thread: the flag is the process's, not the thread's");

        // And the counter saw the refusal, which is what the per-card line reports. Asked of `refusals_ever`, not of
        // the per-card sets: those are cleared whenever any card starts, and tests run in parallel in one process, so
        // the old form of this assertion failed on a green gate (2026-12-17, twice; see `REFUSED_EVER`).
        assert!(super::refusals_ever() > refused_before,
            "a refused archive is counted, or OKOPEN outside= would read 0 while reads were refused");
        drop(_open);
        std::fs::remove_dir_all(&root).ok();
    }

    /// **A migration's target archive opens only when the view holds it.** `<migrationInfo>` rewrites a GUID inside
    /// the open, long after the view is fixed, so the archive holding the new id is one "this card does not name":
    /// the gate refused it, the catalogue the migration then asked was empty (`cat_has=[]`), and the slot was
    /// reported missing although the mod was installed and the id was in its list (2026-12-17,
    /// `nashi.SkirtWithPetticoat_djeeta:5199471 -> nashi.SkirtWithPetticoat:792`). `oklib::with_migration_targets`
    /// is what puts it in; this is the gate it has to satisfy.
    ///
    /// Reverse: drop `target` from the second `NarrowMods::new` and the last assertion fails -- which is exactly
    /// the state the card open was in before the fix.
    /// **The view object's own decision, with no process-wide state touched.** Going through `set_narrow_mods` and
    /// `open_zip` would be closer to the real path, but the view is global and the test binary runs its tests in
    /// parallel: a view left standing for the length of one test refuses every archive every *other* test opens
    /// (three unrelated tests went red on the first try, 2026-12-17). `narrow_allows_archive` asks exactly
    /// `view.visible("mods/<name>", false)`, so that is what is asked here.
    #[test]
    fn a_migration_target_is_visible_only_when_the_view_holds_it() {
        let game = std::path::Path::new("X:/Game");
        let named = std::path::PathBuf::from("X:/Game/mods/Pack/[Who] Named By The Card.zipmod");
        let target = std::path::PathBuf::from("X:/Game/mods/Pack/[Who] The Migrations Target.zipmod");
        let key = |p: &std::path::Path| format!("mods/{}", p.file_name().unwrap().to_string_lossy().to_ascii_lowercase());

        // The view as it was: only what the card names.
        let narrow = super::NarrowMods::new(game, std::slice::from_ref(&named), &[]);
        assert!(narrow.visible(&key(&named), false), "the archive the card names is visible");
        assert!(!narrow.visible(&key(&target), false),
            "an archive outside the view is refused -- this is what blocked the migration's target: the migration \
             fired, the catalogue it then asked was empty, and the slot was reported missing");

        // The view with the migration's target in it, which is what `oklib::with_migration_targets` brings about.
        let wider = super::NarrowMods::new(game, &[named.clone(), target.clone()], &[]);
        assert!(wider.visible(&key(&target), false), "with the target in the view it is visible");
        assert!(wider.visible(&key(&named), false), "and the named one still is");
        // Nothing else came along for the ride.
        assert!(!wider.visible("mods/pack/[who] a stranger.zipmod", false), "the view holds only those two");
    }
}

#[cfg(test)]
mod mapped_index_tests {
    use super::*;

    /// `normalize` gives what it gave when it replaced `\` in a copy first.
    #[test]
    fn normalize_matches_replacing_form() {
        fn replacing(path: &Path) -> String {
            let s = path.to_string_lossy().replace('\\', "/");
            let s = s.strip_prefix("//?/").unwrap_or(&s).to_owned();
            let mut parts: Vec<&str> = Vec::new();
            for part in s.split('/') {
                match part {
                    "" | "." => { if parts.is_empty() && s.starts_with('/') { parts.push(""); } }
                    ".." => { parts.pop(); }
                    p => parts.push(p),
                }
            }
            parts.join("/").to_ascii_lowercase()
        }
        for p in [r"\\?\D:\KoikatuSunshine\Mods\A.zipmod", "//?/d:/x", r"\/?\x", "/a/../../b//", "/../a", "a/..//b", r"C:\A\.\B\..\C",
            "", "/", "?", "//?", r"\\?\", "abc", "./x/./y/", r"E:\OpenKoikatsu\Content\IndependentResources\base_v1\abdata\chara\mm_base.unity3d", "a\\b/Ü/中"] {
            assert_eq!(normalize(Path::new(p)), replacing(Path::new(p)), "{p}");
        }
    }

    /// A replayed library's index read through its mapped cache holds file contents as `Mapped` offsets; they read
    /// and serialize exactly as the `Data` they came from.
    #[test]
    fn mapped_index_matches_loaded_index() {
        let library = std::env::temp_dir().join(format!("ok-mapped-index-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&library);
        std::fs::create_dir_all(&library).unwrap();
        let mut index = Index::default();
        index.files.insert("abdata/list/a.txt".into(), Entry::Data(b"first".to_vec()));
        index.files.insert("abdata/list/b.txt".into(), Entry::Data((0..=255u8).cycle().take(70_000).collect()));
        index.files.insert("abdata/chara/x.unity3d".into(), Entry::Model([7; 16], 42));
        index.files.insert("abdata/missing".into(), Entry::Missing);
        index.dirs.insert("abdata".into(), vec![("list".into(), true)]);
        let mut zip = ZipIndex { names: vec![("abdata/c.csv".into(), 3, 1, false)], entries: BTreeMap::new() };
        zip.entries.insert(0, Entry::Data(b"csv".to_vec()));
        index.zips.insert("mods/m.zipmod".into(), zip);
        let raw = bincode::serialize(&index).unwrap();
        std::fs::write(index_path(&library), lz4_flex::block::compress_prepend_size(&raw)).unwrap();

        let (mapped, map) = mapped_index(&library).expect("mapped index");
        TEST_INDEX_MAP.with(|m| *m.borrow_mut() = Some(map));
        assert!(matches!(mapped.files["abdata/list/b.txt"], Entry::Mapped(..)));
        for (key, entry) in &index.files { assert_eq!(entry_bytes(&mapped.files[key]), entry_bytes(entry), "{key}"); }
        assert_eq!(entry_bytes(&mapped.zips["mods/m.zipmod"].entries[&0]).as_deref(), Some(&b"csv"[..]));
        assert_eq!(bincode::serialize(&mapped).unwrap(), raw, "written back as the original Data entries");
        // The cache is reused, and a replaced index file gets a new one.
        assert!(mapped_index(&library).is_some());
        TEST_INDEX_MAP.with(|m| *m.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&library);
    }

    #[test]
    fn same_archive_name_respects_distinct_author_tags() {
        assert!(same_archive_name("[Makise] Focalors.zipmod", "[makise] focalors.zipmod"));
        assert!(same_archive_name("Focalors.zipmod", "[Makise] Focalors.zipmod"));
        assert!(same_archive_name("[xukmi] Vanilla Plus.zipmod", "[xukmi][KK] Vanilla Plus.zipmod"));
        assert!(!same_archive_name("[Makise] Focalors.zipmod", "[Hitori] Focalors.zipmod"));
        assert!(!same_archive_name("[AuthorA][KK] Hair.zipmod", "[AuthorB][KK] Hair.zipmod"));
    }

    #[test]
    fn real_zip_matches_recorded_detects_repacked_bundle_names() {
        use std::io::Write;
        let zip_path = std::env::temp_dir().join(format!("ok-repacked-zip-{}.zipmod", std::process::id()));
        let _ = std::fs::remove_file(&zip_path);
        {
            let f = std::fs::File::create(&zip_path).unwrap();
            let mut w = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
            w.start_file("manifest.xml", opts).unwrap();
            w.write_all(b"<manifest><guid>[Makise]Focalors</guid><version>1.0</version></manifest>").unwrap();
            w.start_file("abdata/chara/[Makise]Focalors.unity3d", opts).unwrap();
            w.write_all(b"UnityFS-repacked-bundle").unwrap();
            w.finish().unwrap();
        }
        let matching = vec![
            ("manifest.xml".to_string(), 72, 0, false),
            ("abdata/chara/[Makise]Focalors.unity3d".to_string(), 23, 0, false),
        ];
        let stale_kks = vec![
            ("manifest.xml".to_string(), 72, 0, false),
            ("abdata/chara/focalors.unity3d".to_string(), 23, 0, false),
        ];
        assert!(real_zip_matches_recorded(&matching, &zip_path));
        assert!(!real_zip_matches_recorded(&stale_kks, &zip_path));
        let _ = std::fs::remove_file(&zip_path);
    }
}

#[cfg(test)]
mod overlay_alias_tests {
    use super::*;

    /// Two cards record the same archive under different folders: one open must see both their entries.
    #[test]
    fn an_overlay_joins_the_same_archive_under_another_folder() {
        let names = vec![("manifest.xml".to_owned(), 10, 0, false), ("abdata/chara/hair.unity3d".to_owned(), 20, 0, false)];
        let zip = |entries: Vec<(usize, Entry)>| ZipIndex { names: names.clone(), entries: entries.into_iter().collect() };
        let mut index = Index::default();
        index.zips.insert("mods/sideloader modpack/hair.zipmod".to_owned(), zip(vec![(0, Entry::Present(10))]));
        index.zips.insert("mods/hair.zipmod".to_owned(), zip(vec![(1, Entry::Data(b"bundle".to_vec()))]));
        let overlay = replay_overlay_of(index);
        let joined = overlay_zip(&overlay, "mods/sideloader modpack/hair.zipmod").expect("the archive is in the overlay");
        assert!(matches!(joined.entries.get(&0), Some(Entry::Present(10))), "its own entry stays: {:?}", joined.entries);
        assert!(matches!(joined.entries.get(&1), Some(Entry::Data(_))), "the other folder's entry joins it: {:?}", joined.entries);
        // A different archive that happens to share the file name (other entry names) is not joined.
        let mut other = Index::default();
        other.zips.insert("mods/hair.zipmod".to_owned(), ZipIndex { names: vec![("manifest.xml".to_owned(), 99, 0, false)], entries: BTreeMap::from([(1, Entry::Present(1))]) });
        other.zips.insert("mods/sideloader modpack/hair.zipmod".to_owned(), zip(vec![(0, Entry::Present(10))]));
        let overlay = replay_overlay_of(other);
        let kept = overlay_zip(&overlay, "mods/sideloader modpack/hair.zipmod").expect("the archive is in the overlay");
        assert_eq!(kept.entries.len(), 1, "another archive of the same name does not join it: {:?}", kept.entries);
    }
}
