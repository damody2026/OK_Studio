//! Threads: 8 by default; a large batch may ask for more with OK_THREADS=<n> (at most the hardware threads).
// Times opening OK cards from the base library the way the game does (session::open):
//   ok-card-open-bench LIBRARY CARD [CARD ...]
//   ok-card-open-bench --sequence LIBRARY CARD[@OUTFIT] ...   (one uncached open each, in order: card / outfit switches)
// Per card: a cold open (OK_NOCACHE: nothing read from or written to the open cache), then two normal opens
// (the first may build and store the cache, the second should be served by it). Stage timings go to stderr.
use std::{path::Path, sync::atomic::Ordering, time::Instant};

#[global_allocator]
static ALLOC: ok_extract::recycle_alloc::RecyclingAlloc = ok_extract::recycle_alloc::RecyclingAlloc;

/// How busy the machine was while the run happened, and how much of that was somebody else.
///
/// Without this every absolute number out of this tool is unreadable afterwards. This machine carries 25-38% of all
/// cores in the user's own always-on apps, and the slot tool's quiet gate only watches *our* compilers and Unreal,
/// so six consecutive runs of one binary spread 19.7% and the same binary measured 6.3 s, 8.4 s and 11.5 s within
/// one night (2026-11-27, Docs/CARD_OPEN_PERF_20261117.md 第三节). A stored total is only comparable with another
/// one taken under the same `others_pct`; the deterministic work count, and an interleaved A/B, are not.
#[cfg(windows)]
mod machine {
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct FileTime { low: u32, high: u32 }
    extern "system" {
        fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
        fn GetCurrentProcess() -> isize;
        fn GetProcessTimes(h: isize, creation: *mut FileTime, exit: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
    }
    fn ticks(t: FileTime) -> u64 { ((t.high as u64) << 32) | t.low as u64 }
    /// (all-core idle, all-core total, this process's cpu), in 100 ns ticks.
    pub fn sample() -> Option<(u64, u64, u64)> {
        let (mut i, mut k, mut u) = (FileTime::default(), FileTime::default(), FileTime::default());
        // SAFETY: three out-params we own; the call only writes them.
        if unsafe { GetSystemTimes(&mut i, &mut k, &mut u) } == 0 { return None }
        let (mut c, mut e, mut pk, mut pu) = (FileTime::default(), FileTime::default(), FileTime::default(), FileTime::default());
        // SAFETY: a pseudo-handle to this process and four out-params we own.
        if unsafe { GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut pk, &mut pu) } == 0 { return None }
        Some((ticks(i), ticks(k) + ticks(u), ticks(pk) + ticks(pu)))
    }
    /// `{"busy_pct": .., "others_pct": .., "mine_pct": ..}` for the window between two samples, as a share of all cores.
    pub fn load(before: Option<(u64, u64, u64)>, after: Option<(u64, u64, u64)>) -> Option<serde_json::Value> {
        let (b, a) = (before?, after?);
        let total = a.1.checked_sub(b.1).filter(|t| *t > 0)? as f64;
        let idle = a.0.saturating_sub(b.0) as f64;
        let mine = a.2.saturating_sub(b.2) as f64;
        let busy = (total - idle).max(0.0);
        let pct = |x: f64| (x / total * 1000.0).round() / 10.0;
        Some(serde_json::json!({"busy_pct": pct(busy), "mine_pct": pct(mine), "others_pct": pct((busy - mine).max(0.0))}))
    }
}
#[cfg(not(windows))]
mod machine {
    pub fn sample() -> Option<(u64, u64, u64)> { None }
    pub fn load(_: Option<(u64, u64, u64)>, _: Option<(u64, u64, u64)>) -> Option<serde_json::Value> { None }
}

fn run() -> Result<serde_json::Value, String> {
    let args: Vec<_> = std::env::args().collect();
    // ok-card-open-bench --compare LIBRARY CARD...: does a fresh open equal the open cache's (older build's) entry?
    if args.get(1).map(String::as_str) == Some("--compare") {
        let lib = Path::new(args.get(2).ok_or("missing LIBRARY")?);
        std::env::set_var("OK_BASE_LIBRARY", lib);
        // OK_BENCH_PREWARM=1: the reader's startup prewarm first (the layered mods catalogue, OK_FIRSTLOAD=A3, needs it).
        if std::env::var_os("OK_BENCH_PREWARM").is_some() { ok_extract::prewarm(lib)?; }
        let mut rows = Vec::new();
        for card in &args[3..] {
            let (fresh, cached) = ok_extract::open_card_compare_cache(lib, Path::new(card), 0)?;
            if let Some(dir) = std::env::var_os("OK_BENCH_DUMP") {
                let dir = Path::new(&dir);
                let _ = std::fs::write(dir.join("fresh.bin"), &fresh);
                if let Some(c) = &cached { let _ = std::fs::write(dir.join("cached.bin"), c); }
            }
            let verdict = match &cached { None => "no cache entry", Some(c) if *c == fresh => "IDENTICAL", Some(_) => "DIFFERENT" };
            eprintln!("ok-card-open-bench: compare {card}: {verdict} (fresh {} bytes, cached {})", fresh.len(), cached.as_ref().map_or(0, Vec::len));
            rows.push(serde_json::json!({"card": card, "verdict": verdict}));
        }
        return Ok(serde_json::json!({"compare": rows}));
    }
    // ok-card-open-bench --fresh-dump LIBRARY OUTDIR CARD...: every saved outfit of each card opened fresh (no open
    // cache), its session bytes written as OUTDIR/<card stem>_<outfit>.bin. Two runs (OK_TREE_ANSWERS=0 and not) must
    // give the same files: a card's okLt answers only save work (tree_answers.rs).
    if args.get(1).map(String::as_str) == Some("--fresh-dump") {
        let lib = Path::new(args.get(2).ok_or("missing LIBRARY")?);
        let out = Path::new(args.get(3).ok_or("missing OUTDIR")?);
        std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
        std::env::set_var("OK_BASE_LIBRARY", lib);
        let mut rows = Vec::new();
        for card in &args[4..] {
            let bytes = std::fs::read(card).map_err(|e| e.to_string())?;
            let stem = Path::new(card).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            for outfit in 0..ok_extract::tree_answers::outfit_count(&bytes) as i32 {
                let t = Instant::now();
                let (fresh, _) = ok_extract::open_card_compare_cache(lib, Path::new(card), outfit)?;
                std::fs::write(out.join(format!("{stem}_{outfit}.bin")), &fresh).map_err(|e| e.to_string())?;
                rows.push(serde_json::json!({"card": card, "outfit": outfit, "bytes": fresh.len(), "seconds": t.elapsed().as_secs_f64()}));
                // OK_FRESH_STATES=1: also the garment states an OK card is converted and checked in (all 1, 2, 3, the
                // card reader's two preloads), each opened after the previous one in this process.
                if std::env::var_os("OK_FRESH_STATES").is_some() {
                    for (i, states) in [[1u8; 9], [2; 9], [3; 9], [1, 1, 1, 1, 0, 0, 0, 0, 0], [1, 1, 1, 1, 3, 3, 3, 3, 3]].into_iter().enumerate() {
                        let (fresh, _) = ok_extract::with_clothes_states(states, || ok_extract::open_card_compare_cache(lib, Path::new(card), outfit))?;
                        std::fs::write(out.join(format!("{stem}_{outfit}_s{i}.bin")), &fresh).map_err(|e| e.to_string())?;
                    }
                }
            }
        }
        return Ok(serde_json::json!({"fresh": rows}));
    }
    // ok-card-open-bench --diff A.bin B.bin [LIMIT]: where two --fresh-dump sessions differ (ok_extract::session_dump_diff).
    if args.get(1).map(String::as_str) == Some("--diff") {
        let read = |i: usize| std::fs::read(args.get(i).ok_or("usage: --diff A.bin B.bin [LIMIT]")?).map_err(|e| e.to_string());
        let limit = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(60);
        let lines = ok_extract::session_dump_diff(&read(2)?, &read(3)?, limit)?;
        for l in &lines { println!("{l}"); }
        return Ok(serde_json::json!({"differences": lines.len()}));
    }
    // ok-card-open-bench --resolves CARD: the card's sideloader resolve list and body texture ids (diagnostics).
    if args.get(1).map(String::as_str) == Some("--resolves") {
        let card = ok_extract::parse_card(Path::new(args.get(2).ok_or("missing CARD")?))?;
        eprintln!("nip_id={} underhair_id={}", card.nip_id, card.underhair_id);
        for r in &card.resolves { eprintln!("resolve cat={} slot={} local={} guid={} property={}", r.category_no, r.slot, r.local_slot, r.mod_id, r.property); }
        return Ok(serde_json::json!({"resolves": card.resolves.len()}));
    }
    // ok-card-open-bench --abm CARD: the card's bone modifiers (ABMX) and face/body sliders (diagnostics).
    if args.get(1).map(String::as_str) == Some("--abm") {
        let card = ok_extract::parse_card(Path::new(args.get(2).ok_or("missing CARD")?))?;
        for b in &card.abm { eprintln!("abm {} loc={} {:?}", b.name, b.location, b.coord.first().map(|d| (d.scale, d.length, d.pos, d.rot))); }
        eprintln!("shape_face={:?}", card.shape_face);
        return Ok(serde_json::json!({"abm": card.abm.len()}));
    }
    // ok-card-open-bench --switch LIBRARY FRAMES CARD[@OUTFIT] ...: opens the cards in this one process, steps the
    // physics, and prints each part's posed bounds (ok_extract::switch_bounds). Comparing a run of "A B" with a run
    // of "B" alone says whether anything of A survived into B.
    if args.get(1).map(String::as_str) == Some("--switch") {
        std::env::set_var("OK_NOCACHE", "1");
        let lib = Path::new(args.get(2).ok_or("missing LIBRARY")?);
        std::env::set_var("OK_BASE_LIBRARY", lib);
        let frames: u32 = args.get(3).ok_or("missing FRAMES")?.parse().map_err(|_| "FRAMES must be a number")?;
        return ok_extract::switch_bounds(lib, &args[4..], frames);
    }
    if args.get(1).map(String::as_str) == Some("--sequence") {
        std::env::set_var("OK_NOCACHE", "1");
        let lib = Path::new(args.get(2).ok_or("missing LIBRARY")?);
        // Original KKS cards open as the reader opens them: this library plus OK_GAME_ROOT's zipmods they name.
        std::env::set_var("OK_BASE_LIBRARY", lib);
        // OK_BENCH_PREWARM=concurrent: the prewarm runs beside the first open, as in a reader whose card is picked
        // right after startup; any other value: it finishes first.
        let concurrent = std::env::var("OK_BENCH_PREWARM").as_deref() == Ok("concurrent");
        let prewarm = concurrent.then(|| { let lib = lib.to_path_buf(); std::thread::spawn(move || ok_extract::prewarm(&lib)) });
        if !concurrent && std::env::var_os("OK_BENCH_PREWARM").is_some() { ok_extract::prewarm(lib)?; }
        let mut rows = Vec::new();
        let machine_before = machine::sample();
        for spec in &args[3..] {
            let (card, outfit) = spec.rsplit_once('@').map(|(c, o)| (c, o.parse().unwrap_or(0))).unwrap_or((spec.as_str(), 0));
            let start = Instant::now();
            // OK_BENCH_FRESH_THREAD=1: each open on a new thread, as a reader that spawns one per load.
            let parts = if std::env::var_os("OK_BENCH_FRESH_THREAD").is_some() {
                let (lib, card) = (lib.to_path_buf(), Path::new(card).to_path_buf());
                std::thread::spawn(move || ok_extract::open_card_like_reader(&lib, Path::new(""), &card, outfit, [0; 9])).join().map_err(|_| "open panicked")??
            } else { ok_extract::open_card_like_reader(lib, Path::new(""), Path::new(card), outfit, [0; 9])? };
            let seconds = start.elapsed().as_secs_f64();
            eprintln!("ok-card-open-bench: {card}@{outfit} {seconds:.2}s");
            rows.push(serde_json::json!({"card": card, "outfit": outfit, "seconds": seconds, "parts": parts}));
        }
        if let Some(prewarm) = prewarm { prewarm.join().map_err(|_| "prewarm panicked")??; }
        let load = machine::load(machine_before, machine::sample());
        if let Some(l) = &load {
            eprintln!("ok-card-open-bench: machine busy {}% of all cores during the run, {}% of it not mine",
                l["busy_pct"], l["others_pct"]);
        }
        return Ok(serde_json::json!({"library": lib.display().to_string(), "sequence": rows, "machine": load}));
    }
    if args.len() < 3 { return Err("usage: ok-card-open-bench LIBRARY CARD [CARD ...]".into()); }
    let lib = Path::new(&args[1]);
    let mut rows = Vec::new();
    for card in &args[2..] {
        let card = Path::new(card);
        let key = ok_extract::oklib_session_cache_key(lib, card, 0);
        let mut times = Vec::new();
        for (label, nocache) in [("cold", true), ("normal1", false), ("normal2", false)] {
            if nocache { std::env::set_var("OK_NOCACHE", "1"); } else { std::env::remove_var("OK_NOCACHE"); }
            let start = Instant::now();
            let parts = ok_extract::open_session(lib, Some(card), 0)?;
            times.push(serde_json::json!({"run": label, "seconds": start.elapsed().as_secs_f64(), "parts": parts,
                "from_cache": ok_extract::oklib_last_from_cache()}));
        }
        rows.push(serde_json::json!({"card": card.display().to_string(), "bytes": std::fs::metadata(card).map(|m| m.len()).unwrap_or(0),
            "cache_key": key, "runs": times}));
    }
    let _ = Ordering::Relaxed;
    Ok(serde_json::json!({"library": lib.display().to_string(), "cards": rows}))
}
fn main() {
    // The machine-wide rule for ok tools (lib.rs MAX_THREADS): without this, rayon sizes its global
    // pool itself and every bare par_iter here takes all of the machine's cores.
    ok_extract::limit_threads(); match run() { Ok(r) => println!("{}", serde_json::to_string_pretty(&r).unwrap()), Err(e) => { eprintln!("{e}"); std::process::exit(1); } } }
