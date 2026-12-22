//! ok-update: manifests of a release package and update packages between two of them (Docs/PACKAGE_UPDATE.md).
//!
//!   ok-update manifest <root> --out <file> [--list package|all] [--package NAME]
//!       every file of a package folder (path, size, SHA-256). --list package (default): the files its PACKAGE.json
//!       lists, PACKAGE.json itself and the stage's stage.json -- what the zip holds, not what a test run left there.
//!       --list all: every file under <root>, junctions not followed (for a freshly extracted zip).
//!   ok-update make --old <old manifest> --new <new manifest> --new-root <new package folder> --out <folder>
//!       an update package: _update/UPDATE.json, _update/files/<changed and new files>, both manifests,
//!       _update/ok-update.exe and UPDATE.cmd. A new file whose content the old install already has under another path
//!       (a renamed stage) is copied there on the user's machine instead of shipped.
//!   ok-update apply --root <install> --update <install>/_update
//!       on the user's machine (UPDATE.cmd). Refuses, changing nothing, unless the install is the old version (or this
//!       update half-applied). Never touches what the user made or changed: only files the old manifest lists are
//!       replaced or deleted, and only while their content is still the old one; a changed one is kept and the new
//!       content written next to it as <name>.new. Junctions are never entered. Can be run again after an interruption.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

#[derive(Serialize, Deserialize, Clone)]
struct Entry {
    path: String,
    size: u64,
    sha256: String,
}

#[derive(Serialize, Deserialize, Clone)]
struct Manifest {
    format: String,
    schema: u32,
    package: String,
    stage: Option<String>,
    made: String,
    files: Vec<Entry>,
}

#[derive(Serialize, Deserialize, Clone)]
struct Ship {
    path: String,
    size: u64,
    sha256: String,
    /// the content the old install has at this path, if it had the path
    old_sha256: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
struct Copy {
    from: String,
    to: String,
    size: u64,
    sha256: String,
    old_sha256: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Update {
    format: String,
    schema: u32,
    from_package: String,
    to_package: String,
    old_package_json_sha256: String,
    new_package_json_sha256: String,
    old_stage: Option<String>,
    new_stage: Option<String>,
    ship: Vec<Ship>,
    copy: Vec<Copy>,
    delete: Vec<Entry>,
    ship_bytes: u64,
}

const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

fn is_reparse(p: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        match fs::symlink_metadata(p) {
            Ok(m) => m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0,
            Err(_) => false,
        }
    }
    #[cfg(not(windows))]
    {
        fs::symlink_metadata(p).map(|m| m.file_type().is_symlink()).unwrap_or(false)
    }
}

fn join(root: &Path, rel: &str) -> PathBuf {
    let mut p = root.to_path_buf();
    for part in rel.split('/') {
        p.push(part);
    }
    p
}

/// No directory between root and rel's file is a junction or link (deleting through one would delete the target's files).
fn no_reparse_on_the_way(root: &Path, rel: &str) -> bool {
    let mut p = root.to_path_buf();
    let parts: Vec<&str> = rel.split('/').collect();
    for part in &parts[..parts.len().saturating_sub(1)] {
        p.push(part);
        if is_reparse(&p) {
            return false;
        }
    }
    true
}

fn sha_file(p: &Path) -> std::io::Result<String> {
    let mut f = fs::File::open(p)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex(&h.finalize()))
}

/// What the programs write into a base library's work/ at run time: gamefs.rs mapped_index (work/index-cache), oklib.rs
/// model_index (work/model-index), both keyed by their source file's length and time and rebuilt when it changes, and
/// the seal step's scratch cards. Not version controlled, not the library (oklib.rs): neither shipped nor deleted nor
/// checked -- a package that carries some (g carried 93 model indexes) keeps them as a warm start, nothing more.
fn is_runtime_cache(rel: &str) -> bool {
    rel.starts_with("Content/IndependentResources/") && rel.contains("/work/")
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn now_text() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    format!("unix:{s}")
}

fn read_json<T: for<'a> Deserialize<'a>>(p: &Path) -> Result<T, String> {
    let t = fs::read(p).map_err(|e| format!("cannot read {}: {e}", p.display()))?;
    serde_json::from_slice(&t).map_err(|e| format!("{}: {e}", p.display()))
}

fn write_json<T: Serialize>(p: &Path, v: &T) -> Result<(), String> {
    if let Some(d) = p.parent() {
        fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let t = serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?;
    fs::write(p, t).map_err(|e| format!("cannot write {}: {e}", p.display()))
}

/// Hashes the files in parallel (at most 8 threads, the machine's rule).
fn hash_all(root: &Path, rels: &[String]) -> Result<Vec<Entry>, String> {
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let out: Mutex<Vec<Option<Entry>>> = Mutex::new(vec![None; rels.len()]);
    let err: Mutex<Option<String>> = Mutex::new(None);
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= rels.len() {
                    break;
                }
                let p = join(root, &rels[i]);
                match (fs::metadata(&p), sha_file(&p)) {
                    (Ok(m), Ok(h)) => out.lock().unwrap()[i] = Some(Entry { path: rels[i].clone(), size: m.len(), sha256: h }),
                    (Err(e), _) | (_, Err(e)) => *err.lock().unwrap() = Some(format!("{}: {e}", p.display())),
                }
                let d = done.fetch_add(1, Ordering::Relaxed) + 1;
                if d % 2000 == 0 {
                    eprintln!("  hashed {d}/{}", rels.len());
                }
            });
        }
    });
    if let Some(e) = err.into_inner().unwrap() {
        return Err(e);
    }
    Ok(out.into_inner().unwrap().into_iter().map(|e| e.unwrap()).collect())
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), String> {
    for e in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let e = e.map_err(|e| e.to_string())?;
        let p = e.path();
        if is_reparse(&p) {
            continue; // a junction (the launcher's links into Content): never followed
        }
        if p.is_dir() {
            walk(root, &p, out)?;
        } else {
            let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            out.push(rel);
        }
    }
    Ok(())
}

fn cmd_manifest(args: &HashMap<String, String>, pos: &[String]) -> Result<(), String> {
    let root = PathBuf::from(pos.first().ok_or("manifest <root> --out <file>")?);
    let out = PathBuf::from(args.get("out").ok_or("--out <file>")?);
    let list = args.get("list").map(String::as_str).unwrap_or("package");
    let pkg: serde_json::Value = read_json(&root.join("PACKAGE.json"))?;
    let stage = pkg["stage"].as_str().map(str::to_string);
    let mut rels: Vec<String> = Vec::new();
    match list {
        "all" => walk(&root, &root, &mut rels)?,
        "package" => {
            for f in pkg["files"].as_array().ok_or("PACKAGE.json has no files list")? {
                rels.push(f.as_str().ok_or("a files entry is not a string")?.to_string());
            }
            rels.push("PACKAGE.json".into());
            if let Some(s) = &stage {
                let sj = format!("Saved/StreetSocial/Build/{s}/stage.json");
                if join(&root, &sj).is_file() {
                    rels.push(sj);
                }
            }
        }
        other => return Err(format!("--list {other}: package or all")),
    }
    rels.retain(|r| !is_runtime_cache(r));
    rels.sort();
    rels.dedup();
    eprintln!("manifest: {} files under {}", rels.len(), root.display());
    let files = hash_all(&root, &rels)?;
    let name = args.get("package").cloned().unwrap_or_else(|| root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
    let bytes: u64 = files.iter().map(|f| f.size).sum();
    write_json(&out, &Manifest { format: "ok-package-manifest".into(), schema: 1, package: name, stage, made: now_text(), files })?;
    println!("manifest: {} files, {:.2} GB -> {}", rels.len(), bytes as f64 / 1e9, out.display());
    Ok(())
}

fn copy_file(src: &Path, dst: &Path) -> Result<(), String> {
    if let Some(d) = dst.parent() {
        fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    fs::copy(src, dst).map_err(|e| format!("copy {} -> {}: {e}", src.display(), dst.display()))?;
    Ok(())
}

fn cmd_make(args: &HashMap<String, String>) -> Result<(), String> {
    let old: Manifest = read_json(Path::new(args.get("old").ok_or("--old <manifest>")?))?;
    let new: Manifest = read_json(Path::new(args.get("new").ok_or("--new <manifest>")?))?;
    let new_root = PathBuf::from(args.get("new-root").ok_or("--new-root <package folder>")?);
    let out = PathBuf::from(args.get("out").ok_or("--out <folder>")?);
    if out.exists() && fs::read_dir(&out).map(|mut d| d.next().is_some()).unwrap_or(false) {
        return Err(format!("--out must be new or empty: {}", out.display()));
    }
    let old_by_path: HashMap<&str, &Entry> = old.files.iter().map(|e| (e.path.as_str(), e)).collect();
    let mut old_by_sha: HashMap<&str, &Entry> = HashMap::new();
    for e in old.files.iter().filter(|e| !is_runtime_cache(&e.path)) {
        old_by_sha.entry(e.sha256.as_str()).or_insert(e);
    }
    let new_paths: std::collections::HashSet<&str> = new.files.iter().map(|e| e.path.as_str()).collect();
    let pkg_sha = |m: &Manifest| m.files.iter().find(|e| e.path == "PACKAGE.json").map(|e| e.sha256.clone());
    let (old_pj, new_pj) = (pkg_sha(&old).ok_or("old manifest has no PACKAGE.json")?, pkg_sha(&new).ok_or("new manifest has no PACKAGE.json")?);
    let (mut ship, mut copy, mut delete) = (Vec::new(), Vec::new(), Vec::new());
    let mut ship_bytes = 0u64;
    let mut unchanged = 0usize;
    for e in new.files.iter().filter(|e| !is_runtime_cache(&e.path)) {
        let old_here = old_by_path.get(e.path.as_str()).map(|o| o.sha256.clone());
        if old_here.as_deref() == Some(e.sha256.as_str()) {
            unchanged += 1;
            continue;
        }
        if e.path != "PACKAGE.json" {
            if let Some(src) = old_by_sha.get(e.sha256.as_str()) {
                copy.push(Copy { from: src.path.clone(), to: e.path.clone(), size: e.size, sha256: e.sha256.clone(), old_sha256: old_here });
                continue;
            }
        }
        // verify what is shipped is what the new manifest says
        let src = join(&new_root, &e.path);
        let h = sha_file(&src).map_err(|err| format!("{}: {err}", src.display()))?;
        if h != e.sha256 {
            return Err(format!("{} changed since its manifest was made", e.path));
        }
        copy_file(&src, &join(&out.join("_update/files"), &e.path))?;
        ship_bytes += e.size;
        ship.push(Ship { path: e.path.clone(), size: e.size, sha256: e.sha256.clone(), old_sha256: old_here });
    }
    for e in old.files.iter().filter(|e| !is_runtime_cache(&e.path)) {
        if !new_paths.contains(e.path.as_str()) {
            delete.push(e.clone());
        }
    }
    let up = Update {
        format: "ok-package-update".into(),
        schema: 1,
        from_package: old.package.clone(),
        to_package: new.package.clone(),
        old_package_json_sha256: old_pj,
        new_package_json_sha256: new_pj,
        old_stage: old.stage.clone(),
        new_stage: new.stage.clone(),
        ship_bytes,
        ship,
        copy,
        delete,
    };
    write_json(&out.join("_update/UPDATE.json"), &up)?;
    write_json(&out.join("_update/MANIFEST-old.json"), &old)?;
    write_json(&out.join("_update/MANIFEST-new.json"), &new)?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    copy_file(&exe, &out.join("_update/ok-update.exe"))?;
    // ASCII only: cmd misreads non-ASCII lines when the console is in UTF-8 (see StreetSocial.cmd)
    let cmd = "@echo off\r\nsetlocal\r\nchcp 65001 >nul\r\nrem Update this OK Studio folder in place (Docs/PACKAGE_UPDATE.md). Safe to run again.\r\n\
\"%~dp0_update\\ok-update.exe\" apply --root \"%~dp0.\" --update \"%~dp0_update\"\r\nset \"code=%errorlevel%\"\r\npause\r\nexit /b %code%\r\n";
    fs::write(out.join("UPDATE.cmd"), cmd).map_err(|e| e.to_string())?;
    let readme = format!(
        "\u{feff}OK Studio 更新包：{from} -> {to}\r\n\r\n\
這個更新包只能用在 {from} 版的資料夾上。不是的話，它會說明原因而且什麼都不改，請改下載完整包 {full}.zip。\r\n\r\n\
【怎麼用】\r\n\
1. 先關掉讀卡器與 OK Studio。\r\n\
2. 把這個 zip 解壓到 OK Studio 的資料夾，也就是有 OKStudio.cmd 的那一層；問要不要覆蓋時選「全部」。\r\n\
   解壓只會放進 _update 資料夾、UPDATE.cmd 與這份說明，不會直接蓋掉任何檔。\r\n\
3. 雙擊 UPDATE.cmd，等它印出「已經是 {to} 版」。一般約 20 秒到 1 分鐘（硬碟較慢時會久一點）。\r\n\
4. 之後照常用 OKStudio.cmd 啟動。\r\n\r\n\
【你自己的檔會怎樣】\r\n\
- 收藏、設定、編輯過的人物卡、存檔、截圖、場景與自己放進去的卡，都不會被改或刪。\r\n\
- 只有舊版清單裡有、而且內容還是舊版原樣的檔，才會被換掉或刪掉。\r\n\
- 你改過的程式檔會留著，新版內容放在旁邊的 <檔名>.new。\r\n\
- 舊版程式資料夾（Saved\\StreetSocial\\Build 裡的舊 .stage）裡你的設定與存檔，會搬到新版的同一個位置，逐檔核對後才拆掉舊資料夾。\r\n\
- 中途中斷（關機、關視窗）沒關係，再執行一次 UPDATE.cmd 會接著做完。\r\n\
- 磁碟空間不夠、或讀卡器還開著時，它會說明並且什麼都不改。\r\n",
        from = old.package, to = new.package, full = full_zip(&new.package)
    );
    fs::write(out.join("README-UPDATE.txt"), readme).map_err(|e| e.to_string())?;
    println!(
        "update {} -> {}: {} unchanged, {} shipped ({:.2} GB), {} copied in place, {} deleted -> {}",
        old.package, new.package, unchanged, up.ship.len(), ship_bytes as f64 / 1e9, up.copy.len(), up.delete.len(), out.display()
    );
    Ok(())
}

/// Free bytes on the volume holding p (GetDiskFreeSpaceExW); None when it cannot be asked.
fn free_bytes(p: &Path) -> Option<u64> {
    // test hook: pretend the disk has this many bytes free (the disk-full refusal has to be seen once)
    if let Some(v) = std::env::var("OK_UPDATE_TEST_FREE_BYTES").ok().and_then(|v| v.parse().ok()) {
        return Some(v);
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        extern "system" {
            fn GetDiskFreeSpaceExW(dir: *const u16, avail: *mut u64, total: *mut u64, free: *mut u64) -> i32;
        }
        let wide: Vec<u16> = p.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let (mut avail, mut total, mut free) = (0u64, 0u64, 0u64);
        let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut avail, &mut total, &mut free) };
        if ok != 0 { Some(avail) } else { None }
    }
    #[cfg(not(windows))]
    {
        let _ = p;
        None
    }
}

/// Where the install really is when the update was unzipped one level off: the folder above (unzipped into a subfolder
/// of the install) or the one folder below that holds PACKAGE.json (the install sits one level deeper).
fn find_install_nearby(root: &Path) -> Option<PathBuf> {
    if let Some(up) = root.parent() {
        if up.join("PACKAGE.json").is_file() && up.join("OKStudio.cmd").is_file() {
            return Some(up.to_path_buf());
        }
    }
    let mut found = Vec::new();
    if let Ok(rd) = fs::read_dir(root) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() && !is_reparse(&p) && p.join("PACKAGE.json").is_file() && p.join("OKStudio.cmd").is_file() {
                found.push(p);
            }
        }
    }
    if found.len() == 1 { found.pop() } else { None }
}

/// Whether a file that is not what the manifest says still reads as something a person edited, rather than a damaged
/// one: settings and scripts are text (no control bytes, in any encoding; JSON that parses), a card is a
/// whole PNG. Everything else (exe, dll, pak, models ...) nobody edits by hand, so other content there is damage, and so
/// is an empty file.
fn edited_by_hand(p: &Path) -> bool {
    const TEXT: [&str; 17] = ["cfg", "ini", "json", "toml", "txt", "md", "xml", "csv", "tsv", "lua", "cmd", "bat", "ps1", "html", "css", "js", "dui"];
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if ext != "png" && !TEXT.contains(&ext.as_str()) {
        return false;
    }
    let Ok(b) = fs::read(p) else { return false };
    if ext == "png" {
        return b.starts_with(b"\x89PNG\r\n\x1a\n") && b.windows(8).any(|w| w == b"IEND\xae\x42\x60\x82");
    }
    if b.is_empty() {
        return false;
    }
    if b.starts_with(&[0xff, 0xfe]) || b.starts_with(&[0xfe, 0xff]) {
        return b.len() % 2 == 0 && b[2..].iter().any(|x| *x != 0);
    }
    if b.iter().any(|x| *x < 0x20 && !matches!(*x, b'\t' | b'\r' | b'\n' | 0x0c)) {
        return false;
    }
    let text = b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b);
    if ext == "json" {
        return serde_json::from_slice::<serde_json::Value>(text).is_ok();
    }
    true
}

fn locked(p: &Path) -> bool {
    p.is_file() && fs::OpenOptions::new().write(true).open(p).is_err()
}

/// Puts new content at rel: skips it if already there, writes it if the path is free or still holds the old content,
/// and otherwise (the user changed it, or put their own file there) keeps theirs and writes <name>.new next to it.
fn place(root: &Path, rel: &str, src: &Path, sha: &str, old_sha: Option<&str>, kept: &mut Vec<String>) -> Result<bool, String> {
    let dst = join(root, rel);
    if !no_reparse_on_the_way(root, rel) {
        return Err(format!("{rel}: a folder on its way is a link; not writing through it"));
    }
    if dst.is_file() {
        let cur = sha_file(&dst).map_err(|e| format!("{}: {e}", dst.display()))?;
        if cur == sha {
            return Ok(false);
        }
        if old_sha != Some(cur.as_str()) {
            let side = PathBuf::from(format!("{}.new", dst.display()));
            copy_file(src, &side)?;
            kept.push(rel.to_string());
            return Ok(false);
        }
    }
    let tmp = PathBuf::from(format!("{}.ok-update-tmp", dst.display()));
    copy_file(src, &tmp)?;
    let h = sha_file(&tmp).map_err(|e| e.to_string())?;
    if h != sha {
        let _ = fs::remove_file(&tmp);
        return Err(format!("{rel}: the copy does not match ({h}); the update files may be damaged"));
    }
    if dst.exists() {
        fs::remove_file(&dst).map_err(|e| format!("{}: {e}", dst.display()))?;
    }
    fs::rename(&tmp, &dst).map_err(|e| format!("{}: {e}", dst.display()))?;
    Ok(true)
}

/// Removes the empty folders under dir (and dir if it ends up empty), never entering a junction; junctions inside the
/// old stage are removed as links (remove_dir on a junction deletes the link, not its target).
fn prune(dir: &Path, remove_links: bool) -> bool {
    if is_reparse(dir) {
        return if remove_links { fs::remove_dir(dir).is_ok() } else { false };
    }
    let Ok(rd) = fs::read_dir(dir) else { return false };
    let mut empty = true;
    for e in rd.flatten() {
        let p = e.path();
        if is_reparse(&p) {
            if !(remove_links && fs::remove_dir(&p).is_ok()) {
                empty = false;
            }
        } else if p.is_dir() {
            if !prune(&p, remove_links) {
                empty = false;
            }
        } else {
            empty = false;
        }
    }
    empty && fs::remove_dir(dir).is_ok()
}

fn walk_user_files(dir: &Path, base: &Path, out: &mut Vec<String>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if is_reparse(&p) {
            continue; // the launcher's links into Content: never entered
        }
        if p.is_dir() {
            walk_user_files(&p, base, out);
        } else if let Ok(r) = p.strip_prefix(base) {
            out.push(r.to_string_lossy().replace('\\', "/"));
        }
    }
}

/// Cards the reader saved before it had MyCards (2026-12-21, F 0ab7b889f): they were written into the stage, at
/// <stage>/Windows/OpenKoikatsu/Saved/EditedCards, where the player never looks and the card list does not read. A
/// version that saves into <package root>/MyCards ships MyCards/README.txt; only then do they move there, so an update
/// to an older version never hides them. Never over a card that is already there: the same name with the same content
/// lets the old copy go, the same name with other content gets " (2)", " (3)"... Copy, check, then remove the
/// original, as migrate_stage does. Runs on every apply, so an interrupted one finishes on the next.
fn move_saved_cards(root: &Path, up: &Update, newm: &Manifest, cards: &mut usize, cards_stayed: &mut Vec<String>) -> Result<(), String> {
    if !newm.files.iter().any(|e| e.path == "MyCards/README.txt") || !no_reparse_on_the_way(root, "MyCards/README.txt") {
        return Ok(());
    }
    let dst_dir = join(root, "MyCards");
    if is_reparse(&dst_dir) {
        return Ok(());
    }
    let mut stages: Vec<&String> = up.new_stage.iter().chain(up.old_stage.iter()).collect();
    stages.dedup();
    for stage in stages {
        let rel = format!("Saved/StreetSocial/Build/{stage}/Windows/OpenKoikatsu/Saved/EditedCards");
        let src_dir = join(root, &rel);
        if !src_dir.is_dir() || is_reparse(&src_dir) || !no_reparse_on_the_way(root, &format!("{rel}/x")) {
            continue;
        }
        let mut names: Vec<String> = fs::read_dir(&src_dir)
            .map_err(|e| format!("{}: {e}", src_dir.display()))?
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.to_lowercase().ends_with(".png"))
            .collect();
        names.sort();
        if names.is_empty() {
            continue;
        }
        fs::create_dir_all(&dst_dir).map_err(|e| format!("{}: {e}", dst_dir.display()))?;
        for name in &names {
            let src = src_dir.join(name);
            let Ok(sha) = sha_file(&src) else {
                cards_stayed.push(format!("{rel}/{name}"));
                continue;
            };
            let (stem, ext) = match name.rfind('.') {
                Some(i) => (&name[..i], &name[i..]),
                None => (name.as_str(), ""),
            };
            // the first free name, or a card already there with this content
            let mut dst = None;
            let mut same = false;
            for k in 1..1000 {
                let cand = dst_dir.join(if k == 1 { name.clone() } else { format!("{stem} ({k}){ext}") });
                if !cand.exists() {
                    dst = Some(cand);
                    break;
                }
                if sha_file(&cand).ok().as_deref() == Some(sha.as_str()) {
                    same = true;
                    break;
                }
            }
            if same {
                fs::remove_file(&src).map_err(|e| format!("{}: {e}", src.display()))?;
                *cards += 1;
                continue;
            }
            let Some(dst) = dst else {
                cards_stayed.push(format!("{rel}/{name}"));
                continue;
            };
            let tmp = PathBuf::from(format!("{}.ok-update-tmp", dst.display()));
            if fs::copy(&src, &tmp).is_err() || sha_file(&tmp).ok().as_deref() != Some(sha.as_str()) {
                let _ = fs::remove_file(&tmp);
                cards_stayed.push(format!("{rel}/{name}"));
                continue;
            }
            fs::rename(&tmp, &dst).map_err(|e| format!("{}: {e}", dst.display()))?;
            if sha_file(&dst).ok().as_deref() != Some(sha.as_str()) {
                cards_stayed.push(format!("{rel}/{name}"));
                continue;
            }
            fs::remove_file(&src).map_err(|e| format!("{}: {e}", src.display()))?;
            *cards += 1;
        }
        // the folder goes when nothing is left in it (the reader still lists it while it exists)
        let _ = fs::remove_dir(&src_dir);
    }
    Ok(())
}

fn migrate_stage(root: &Path, up: &Update, moved: &mut usize, stayed: &mut Vec<String>) -> Result<(), String> {
    let (Some(o), Some(n)) = (&up.old_stage, &up.new_stage) else { return Ok(()) };
    if o == n {
        return Ok(());
    }
    let od = join(root, &format!("Saved/StreetSocial/Build/{o}"));
    let nd = join(root, &format!("Saved/StreetSocial/Build/{n}"));
    if !od.is_dir() || is_reparse(&od) {
        return Ok(());
    }
    let mut rels = Vec::new();
    walk_user_files(&od, &od, &mut rels);
    rels.sort();
    for rel in &rels {
        let src = join(&od, rel);
        let dst = join(&nd, rel);
        if !no_reparse_on_the_way(&nd, rel) {
            stayed.push(format!("{o}/{rel}"));
            continue;
        }
        let Ok(sha) = sha_file(&src) else {
            stayed.push(format!("{o}/{rel}"));
            continue;
        };
        if dst.is_file() {
            // already there (an earlier run moved a copy, or the new version has the same content): the old one can go
            if sha_file(&dst).ok().as_deref() == Some(sha.as_str()) {
                fs::remove_file(&src).map_err(|e| format!("{}: {e}", src.display()))?;
                *moved += 1;
                continue;
            }
            // the user's settings and saves win (the same rule as a changed settings file): the factory copy goes
            // next to it as <name>.new and the user's moves in
            let side = PathBuf::from(format!("{}.new", dst.display()));
            if rel.starts_with("Windows/OpenKoikatsu/Saved/") && !side.exists() && fs::rename(&dst, &side).is_ok() {
                // fall through to the move below
            } else {
                stayed.push(format!("{o}/{rel}"));
                continue;
            }
        }
        if let Some(d) = dst.parent() {
            fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        // copy, check, then remove the original: an interruption leaves both, never neither
        let tmp = PathBuf::from(format!("{}.ok-update-tmp", dst.display()));
        if fs::copy(&src, &tmp).is_err() || sha_file(&tmp).ok().as_deref() != Some(sha.as_str()) {
            let _ = fs::remove_file(&tmp);
            stayed.push(format!("{o}/{rel}"));
            continue;
        }
        fs::rename(&tmp, &dst).map_err(|e| format!("{}: {e}", dst.display()))?;
        if sha_file(&dst).ok().as_deref() != Some(sha.as_str()) {
            stayed.push(format!("{o}/{rel}"));
            continue;
        }
        fs::remove_file(&src).map_err(|e| format!("{}: {e}", src.display()))?;
        *moved += 1;
    }
    if stayed.is_empty() {
        // only empty folders and the junctions are left: links removed as links, never entered
        if !prune(&od, true) {
            println!("  舊的 {o} 資料夾沒能完全拆掉（可能有程式正開著裡面的檔）：{}", od.display());
        }
    } else {
        // keep the folder, but its empty subfolders and links can go
        let _ = prune(&od, true);
    }
    Ok(())
}

fn cmd_apply(args: &HashMap<String, String>) -> Result<i32, String> {
    let root = PathBuf::from(args.get("root").ok_or("--root <install>")?);
    let upd_dir = PathBuf::from(args.get("update").ok_or("--update <folder>")?);
    let up: Update = read_json(&upd_dir.join("UPDATE.json"))?;
    let newm: Manifest = read_json(&upd_dir.join("MANIFEST-new.json"))?;
    println!("OK Studio 更新：{} -> {}", up.from_package, up.to_package);
    println!("資料夾：{}", root.display());

    // 1. which version is here
    let pj = root.join("PACKAGE.json");
    if !pj.is_file() {
        println!("\n這裡不是 OK Studio 的資料夾（沒有 PACKAGE.json 和 OKStudio.cmd）：{}", root.display());
        match find_install_nearby(&root) {
            Some(real) => println!("OK Studio 在：{}\n請把 _update 資料夾和 UPDATE.cmd 移到那裡（和 OKStudio.cmd 放在同一層），再執行一次 UPDATE.cmd。", real.display()),
            None => println!("請把更新包解壓到 OK Studio 的資料夾（有 OKStudio.cmd 的那一層），再執行 UPDATE.cmd。"),
        }
        println!("什麼都沒有改。");
        return Ok(4);
    }
    let cur = sha_file(&pj).map_err(|e| format!("{}: {e}", pj.display()))?;
    let finished = cur == up.new_package_json_sha256;
    if !finished && cur != up.old_package_json_sha256 {
        println!("\n這個資料夾不是 {} 版，這個更新包不能用在它上面。什麼都沒有改。", up.from_package);
        println!("請下載完整包 {}.zip。", full_zip(&up.to_package));
        return Ok(2);
    }

    // 2. nothing of ours may be running
    let mut busy = Vec::new();
    let mut check = |rel: &str| {
        let lower = rel.to_lowercase();
        if (lower.ends_with(".exe") || lower.ends_with(".dll")) && locked(&join(&root, rel)) {
            busy.push(rel.to_string());
        }
    };
    for s in &up.ship { check(&s.path) }
    for c in &up.copy { check(&c.to) }
    for d in &up.delete { check(&d.path) }
    if !busy.is_empty() {
        println!("\n讀卡器／OK Studio（或它們的工具）還開著，下面的檔正在使用中：");
        for b in busy.iter().take(5) {
            println!("  {b}");
        }
        println!("請先關掉它們，再執行一次 UPDATE.cmd。什麼都沒有改。");
        return Ok(3);
    }

    // 3. what the update copies from the old install must still be there, unchanged (checked before any change)
    if !finished {
        let mut missing = Vec::new();
        for c in &up.copy {
            let dst = join(&root, &c.to);
            if dst.is_file() && sha_file(&dst).ok().as_deref() == Some(c.sha256.as_str()) {
                continue; // already done by an earlier run
            }
            let src = join(&root, &c.from);
            if sha_file(&src).ok().as_deref() != Some(c.sha256.as_str()) {
                missing.push(c.from.clone());
            }
        }
        if !missing.is_empty() {
            println!("\n原本的安裝少了或改過這些檔，更新包需要它們：");
            for m in missing.iter().take(10) {
                println!("  {m}");
            }
            println!("什麼都沒有改。請下載完整包 {}.zip。", full_zip(&up.to_package));
            return Ok(2);
        }
    }

    // 4. room for the new files (written next to the old ones before those go), plus a margin
    if !finished {
        let need: u64 = up.ship.iter().map(|s| s.size).sum::<u64>() + up.copy.iter().map(|c| c.size).sum::<u64>() + (1u64 << 30);
        if let Some(free) = free_bytes(&root) {
            if free < need {
                println!("\n磁碟空間不夠：這次更新要 {:.1} GB（含 1 GB 餘量），{} 所在的磁碟只剩 {:.1} GB。", need as f64 / 1e9, root.display(), free as f64 / 1e9);
                println!("請先騰出空間再執行一次 UPDATE.cmd。什麼都沒有改。");
                return Ok(5);
            }
        }
    }

    let mut kept: Vec<String> = Vec::new();
    let (mut wrote, mut deleted, mut kept_old) = (0usize, 0usize, Vec::new());
    let (mut moved, mut stayed): (usize, Vec<String>) = (0, Vec::new());
    let (mut cards, mut cards_stayed): (usize, Vec<String>) = (0, Vec::new());
    if !finished {
        // 4. files from the old install that the new one has elsewhere (a renamed stage)
        for (i, c) in up.copy.iter().enumerate() {
            if place(&root, &c.to, &join(&root, &c.from), &c.sha256, c.old_sha256.as_deref(), &mut kept)? {
                wrote += 1;
            }
            if (i + 1) % 500 == 0 {
                println!("  複製 {}/{}", i + 1, up.copy.len());
            }
        }
        // 5. new and changed files; PACKAGE.json last, so a half-applied update still reads as the old version
        let files = upd_dir.join("files");
        for (i, s) in up.ship.iter().filter(|s| s.path != "PACKAGE.json").enumerate() {
            if place(&root, &s.path, &join(&files, &s.path), &s.sha256, s.old_sha256.as_deref(), &mut kept)? {
                wrote += 1;
            }
            if (i + 1) % 500 == 0 {
                println!("  寫入 {}/{}", i + 1, up.ship.len());
            }
        }
        // 7. files the new version no longer has: only while they still hold the old content
        for d in &up.delete {
            let p = join(&root, &d.path);
            if !p.is_file() {
                continue;
            }
            if !no_reparse_on_the_way(&root, &d.path) {
                kept_old.push(d.path.clone());
                continue;
            }
            if sha_file(&p).ok().as_deref() == Some(d.sha256.as_str()) {
                fs::remove_file(&p).map_err(|e| format!("{}: {e}", p.display()))?;
                deleted += 1;
            } else {
                kept_old.push(d.path.clone());
            }
        }
        // 8. a renamed stage: everything left in the old one after the deletions is the user's (settings, saved and
        // edited cards, saves, screenshots, scenes, changed files) -- moved to the same place in the new stage and
        // checked there before the old folder goes; what cannot move stays, and the old folder with it.
        migrate_stage(&root, &up, &mut moved, &mut stayed)?;
        // empty folders the deleted files leave behind
        let mut dirs: Vec<PathBuf> = up.delete.iter().filter_map(|d| join(&root, &d.path).parent().map(Path::to_path_buf)).collect();
        dirs.sort();
        dirs.dedup();
        for d in dirs.iter().rev() {
            if d.starts_with(&root) && d.is_dir() && !is_reparse(d) {
                let _ = prune(d, false);
            }
        }
        let pjs = up.ship.iter().find(|s| s.path == "PACKAGE.json").ok_or("the update has no PACKAGE.json")?;
        place(&root, "PACKAGE.json", &join(&upd_dir.join("files"), "PACKAGE.json"), &pjs.sha256, Some(&up.old_package_json_sha256), &mut kept)?;
    }

    // 9. cards saved inside the stage by a version before MyCards: to <root>/MyCards (every apply, see move_saved_cards)
    move_saved_cards(&root, &up, &newm, &mut cards, &mut cards_stayed)?;

    // 8. every file of the new version, checked
    println!("  逐檔核對 {} 個檔…", newm.files.len());
    let rels: Vec<String> = newm.files.iter().map(|e| e.path.clone()).collect();
    let next = AtomicUsize::new(0);
    let bad: Mutex<Vec<String>> = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= rels.len() {
                    break;
                }
                let e = &newm.files[i];
                if sha_file(&join(&root, &e.path)).ok().as_deref() != Some(e.sha256.as_str()) {
                    bad.lock().unwrap().push(e.path.clone());
                }
            });
        }
    });
    // a file the user changed is kept; an earlier run left the new content next to it as <name>.new
    for b in bad.lock().unwrap().iter() {
        let e = newm.files.iter().find(|e| &e.path == b).unwrap();
        let side = PathBuf::from(format!("{}.new", join(&root, b).display()));
        if !kept.contains(b) && sha_file(&side).ok().as_deref() == Some(e.sha256.as_str()) {
            kept.push(b.clone());
        }
    }
    // A file both versions have with the same content is not in the update at all: nothing wrote it, so other content
    // there is the user's own edit (Config/UncensorSelector.cfg, 2026-12-22 -- the update said "does not match, get the
    // full package" and exited 1 over it) unless the file is gone or no longer reads as what it is.
    let written: std::collections::HashSet<&str> = up.ship.iter().map(|s| s.path.as_str()).chain(up.copy.iter().map(|c| c.to.as_str())).collect();
    let (mut own, mut bad): (Vec<String>, Vec<String>) = bad
        .into_inner()
        .unwrap()
        .into_iter()
        .filter(|b| !kept.contains(b))
        .partition(|b| !written.contains(b.as_str()) && edited_by_hand(&join(&root, b)));
    own.sort();
    bad.sort();
    write_json(&root.join("MANIFEST.json"), &newm)?;
    println!("\n結果：寫入 {wrote} 個、刪除 {deleted} 個舊檔。");
    if !kept.is_empty() {
        println!("你改過的 {} 個檔保留原樣，新版內容放在旁邊的 .new：", kept.len());
        for k in kept.iter().take(10) {
            println!("  {k}");
        }
    }
    if !own.is_empty() {
        println!("保留了你改過的 {} 個檔（這次更新沒有動到它們，兩版內容相同）：", own.len());
        for k in &own {
            println!("  {k}");
        }
    }
    if moved > 0 {
        println!("你在舊 stage 裡的 {moved} 個檔（設定、存的卡、存檔、截圖、場景等）已搬到新 stage 的同一個位置，逐檔核對過。");
    }
    if cards > 0 {
        println!("你存的 {cards} 張人物卡已搬到 OK Studio 資料夾裡的 MyCards（同名不同內容的檔名後加了 (2)），逐檔核對過。");
    }
    if !cards_stayed.is_empty() {
        println!("有 {} 張存的人物卡沒能搬到 MyCards，留在原處：", cards_stayed.len());
        for k in cards_stayed.iter().take(10) {
            println!("  {k}");
        }
    }
    if !stayed.is_empty() {
        println!("舊 stage 裡有 {} 個檔沒搬（新 stage 同一個位置已有不同內容，或搬不動），舊資料夾留著沒刪：", stayed.len());
        for k in stayed.iter().take(10) {
            println!("  {k}");
        }
    }
    if !kept_old.is_empty() {
        println!("{} 個舊檔被改過或在連結裡，沒有刪：", kept_old.len());
        for k in kept_old.iter().take(10) {
            println!("  {k}");
        }
    }
    if !bad.is_empty() {
        println!("\n有 {} 個檔不見了或損壞，和 {} 版對不上：", bad.len(), up.to_package);
        for k in bad.iter().take(10) {
            println!("  {k}");
        }
        println!("請再執行一次 UPDATE.cmd；還是不行就下載完整包 {}.zip。", full_zip(&up.to_package));
        return Ok(1);
    }
    println!("已經是 {} 版。可以關掉這個視窗，照常用 OKStudio.cmd 啟動。", up.to_package);
    // the update's own files are no longer needed
    let _ = fs::remove_dir_all(upd_dir.join("files"));
    Ok(0)
}

/// The full package's zip name: tags are "Full-<date>" already ("Full-Full-20261218r.zip" was printed, 2026-12-18).
fn full_zip(tag: &str) -> String {
    if tag.starts_with("Full-") { tag.to_string() } else { format!("Full-{tag}") }
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = argv.first().cloned() else {
        eprintln!("ok-update manifest|make|apply ... (Docs/PACKAGE_UPDATE.md)");
        return ExitCode::from(64);
    };
    let mut args = HashMap::new();
    let mut pos = Vec::new();
    let mut i = 1;
    while i < argv.len() {
        if let Some(k) = argv[i].strip_prefix("--") {
            args.insert(k.to_string(), argv.get(i + 1).cloned().unwrap_or_default());
            i += 2;
        } else {
            pos.push(argv[i].clone());
            i += 1;
        }
    }
    let r = match cmd.as_str() {
        "manifest" => cmd_manifest(&args, &pos).map(|_| 0),
        "make" => cmd_make(&args).map(|_| 0),
        "apply" => cmd_apply(&args),
        _ => Err(format!("unknown command {cmd}")),
    };
    let _ = std::io::stdout().flush();
    match r {
        Ok(c) => ExitCode::from(c as u8),
        Err(e) => {
            eprintln!("ok-update: {e}");
            println!("\n出錯了：{e}\n可以再執行一次 UPDATE.cmd（會從中斷的地方繼續）。");
            ExitCode::from(1)
        }
    }
}

