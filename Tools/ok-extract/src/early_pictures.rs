//! **Pictures an original card's open will want, worked out while it reads its body and head** (2026-12-22).
//!
//! The face composite and the masks a top cuts out of the body and underwear depend on the card alone, yet the open's
//! own thread made them one after another between other steps: 秋无际 0.33 s for turning one mask over and 0.35 s for the
//! face, with most of the pool idle. They start here right after the lists are read. The open takes each where it used
//! to make it: finished -- it has it; being made -- it waits for the rest; not begun (the pool was busy) -- it makes it
//! itself, so nothing ever waits for a free pool thread.
//!
//! Only a foreground open of an original card: a conversion and an OK card's open record or replay every question in
//! order on their own thread. `OK_NO_EARLY_PICTURES=1` turns it off.
use crate::{card::CardInfo, list::ChaListCatalog};
use std::{cell::RefCell, collections::HashMap, path::{Path, PathBuf}, sync::{Arc, Condvar, Mutex}};

type Picture = Option<Vec<u8>>;
enum State { Waiting, Running, Done(Picture), Failed, Taken }
struct Job { name: &'static str, state: Mutex<State>, finished: Condvar }
impl Job {
    fn new(name: &'static str) -> Arc<Self> { Arc::new(Job { name, state: Mutex::new(State::Waiting), finished: Condvar::new() }) }
    fn run(&self, make: impl FnOnce() -> Picture) {
        {
            let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if !matches!(*s, State::Waiting) { return; }
            *s = State::Running;
        }
        let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(make));
        *self.state.lock().unwrap_or_else(|e| e.into_inner()) = made.map_or(State::Failed, State::Done);
        self.finished.notify_all();
    }
    /// The picture, or None when the asker has to make it (it was not begun, it failed, or it was taken before).
    fn take(&self) -> Option<Picture> {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        while matches!(*s, State::Running) { s = self.finished.wait(s).unwrap_or_else(|e| e.into_inner()); }
        match std::mem::replace(&mut *s, State::Taken) {
            State::Done(p) => {
                #[cfg(test)]
                if p.is_some() { TAKEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst); }
                Some(p)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
static TAKEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

struct Early { digest: u64, outfit: i32, jobs: Vec<Arc<Job>> }
thread_local! { static EARLY: RefCell<Option<Early>> = const { RefCell::new(None) }; }

/// Ends the open's early pictures: none is begun any more, and the ones being made are waited for (they read the
/// card's own view of the installation, which ends with the open).
pub(crate) struct EarlyGuard(());
impl Drop for EarlyGuard {
    fn drop(&mut self) { if let Some(early) = EARLY.with(|e| e.borrow_mut().take()) { for job in &early.jobs { let _ = job.take(); } } }
}

const FACE: &str = "face";
const MASKS: [&str; 3] = ["OverBodyMask", "OverBraMask", "OverInnerMask"];

pub(crate) fn start(game: &Path, card: Option<&CardInfo>, vanilla: &Arc<ChaListCatalog>, mods: &Arc<ChaListCatalog>,
    guids: &HashMap<String, PathBuf>, outfit: i32) -> EarlyGuard {
    let guard = EarlyGuard(());
    let Some(card) = card else { return guard };
    if std::env::var_os("OK_NO_EARLY_PICTURES").is_some() || !crate::oklib::opening_original_card()
        || crate::entries::thread_is_background() || std::env::var("OK_FACE_LEGACY").as_deref() == Ok("1") { return guard; }
    let inputs = Arc::new((game.to_path_buf(), card.clone(), vanilla.clone(), mods.clone(), guids.clone()));
    let mut early = Early { digest: card.source_digest, outfit, jobs: Vec::new() };
    for name in MASKS.into_iter().filter(|m| *m == MASKS[0] || !crate::looks::only()).chain([FACE]) {
        let (job, inputs) = (Job::new(name), inputs.clone());
        early.jobs.push(job.clone());
        let (pack, switches) = (crate::oklib::current_pack_scope(), crate::profile::snapshot());
        let (states, requested) = (crate::unity::clothes_states(), crate::unity::requested_clothes_states());
        rayon::spawn(move || job.run(|| {
            let _pack = crate::oklib::enter_pack_scope(pack);
            let _switches = crate::profile::scope(&switches);
            let _requested = crate::unity::request_clothes_states(requested);
            let _states = crate::unity::set_session_clothes_states(states);
            let (game, card, vanilla, mods, guids) = &*inputs;
            if job.name == FACE {
                crate::face_create_source::compose(game, vanilla, mods, card, card.skin_color, card.skin_sub_color, outfit, guids)
            } else { crate::clothes_texture::over_layer_mask_png_now(game, card, vanilla, mods, guids, outfit, job.name) }
        }));
    }
    EARLY.with(|e| *e.borrow_mut() = Some(early));
    guard
}

fn take(name: &str, card: &CardInfo, outfit: i32) -> Option<Picture> {
    let job = EARLY.with(|e| e.borrow().as_ref().filter(|e| e.digest == card.source_digest && e.outfit == outfit)
        .and_then(|e| e.jobs.iter().find(|j| j.name == name).cloned()))?;
    job.take()
}
/// `over_layer_mask_png_now`'s answer for this card, when it was made early.
pub(crate) fn mask(key: &str, card: &CardInfo, outfit: i32) -> Option<Picture> { take(key, card, outfit) }
/// `face_create_source::compose`'s answer. Not when the head turned out to be another than the card names
/// (`head_mod_not_drawn`, found after these began), nor for other colours than the card's.
pub(crate) fn face(card: &CardInfo, skin: [f32; 4], skin_sub: [f32; 4], outfit: i32) -> Option<Picture> {
    if card.head_mod_not_drawn || skin != card.skin_color || skin_sub != card.skin_sub_color { return None; }
    take(FACE, card, outfit)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The pictures made early are the ones the open makes itself**, part by part and byte for byte, over the cards of
    /// `OK_EARLY_CARDS` (a list file). Each card is opened with them and without. `OK_TEST_GAME_ROOT`.
    /// Reverse: hand the face for another outfit's overlays, or turn a mask over once more -- the texture differs.
    #[test]
    #[ignore = "opens local character cards (OK_EARLY_CARDS, OK_TEST_GAME_ROOT)"]
    fn an_open_with_early_pictures_is_the_open_without() {
        let list = std::env::var("OK_EARLY_CARDS").expect("OK_EARLY_CARDS=<list file>");
        let game = crate::test_support::game_path("");
        if std::env::var("OK_BASE_LIBRARY").is_err() { std::env::set_var("OK_BASE_LIBRARY", crate::repo_root().join("Content/IndependentResources/base_v1").to_string_lossy().into_owned()); }
        // Without this the second open takes the first one's masks and face from the view's memo, and any two are equal
        // (that is how this test first passed with the masks turned over).
        std::env::set_var("OK_NO_VIEW_MEMO", "1");
        let open = |card: &str| -> Vec<String> {
            let (g, p) = (std::ffi::CString::new(game.to_string_lossy().as_ref()).unwrap(), std::ffi::CString::new(card).unwrap());
            let (mut out, mut err) = (std::ptr::null_mut(), vec![0i8; 2048]);
            let st = unsafe { crate::ffi::session_open(g.as_ptr(), p.as_ptr(), 0, &mut out, err.as_mut_ptr(), err.len() as i32) };
            assert!(st == 0 && !out.is_null(), "{card}: {}", unsafe { std::ffi::CStr::from_ptr(err.as_ptr()) }.to_string_lossy());
            let session = unsafe { Box::from_raw(out) };
            let crc = |b: Option<&[u8]>| b.map(|b| (b.len(), crc32fast::hash(b)));
            session.parts.iter().map(|p| {
                let mut tex: Vec<_> = p.shader_textures.iter().map(|(k, v)| (k.clone(), v.len(), crc32fast::hash(v))).collect();
                tex.sort();
                format!("{} {} main={:?} alpha={:?} {tex:?}", p.role, p.name, crc(p.png.as_ref().map(|v| &**v)), crc(p.alpha_mask.as_ref().map(|v| &**v)))
            }).collect()
        };
        let (mut cards, mut made) = (0, 0);
        for card in std::fs::read_to_string(&list).unwrap().lines().map(|l| l.trim_start_matches('\u{feff}').trim()).filter(|l| !l.is_empty()) {
            let before = TAKEN.load(std::sync::atomic::Ordering::SeqCst);
            let early = open(card);
            made += TAKEN.load(std::sync::atomic::Ordering::SeqCst) - before;
            std::env::set_var("OK_NO_EARLY_PICTURES", "1");
            let plain = open(card);
            std::env::remove_var("OK_NO_EARLY_PICTURES");
            assert_eq!(early.len(), plain.len(), "{card}");
            for (a, b) in early.iter().zip(&plain) { assert_eq!(a, b, "{card}"); }
            cards += 1;
        }
        println!("EARLY cards={cards} pictures taken from the pool={made}");
        assert!(cards > 0 && made > 0, "nothing was made early");
    }

    /// A picture not begun is left to the asker and never made after; one being made is waited for; one that failed is
    /// the asker's again. Reverse: let `run` begin whatever the state is -- the picture is made twice.
    #[test]
    fn the_asker_waits_only_for_a_picture_that_is_being_made() {
        let job = Job::new("x");
        assert!(job.take().is_none(), "not begun: the asker makes it");
        let begun = std::sync::atomic::AtomicBool::new(false);
        job.run(|| { begun.store(true, std::sync::atomic::Ordering::SeqCst); None });
        assert!(!begun.load(std::sync::atomic::Ordering::SeqCst), "begun after the asker took it over");
        let job = Job::new("x");
        let (began, go) = (std::sync::mpsc::channel(), std::sync::mpsc::channel::<()>());
        let worker = { let job = job.clone(); std::thread::spawn(move || job.run(|| { began.0.send(()).unwrap(); go.1.recv().unwrap(); Some(vec![7]) })) };
        began.1.recv().unwrap();
        let asker = { let job = job.clone(); std::thread::spawn(move || job.take()) };
        std::thread::sleep(std::time::Duration::from_millis(30));
        assert!(!asker.is_finished(), "it waits for the picture being made");
        go.0.send(()).unwrap();
        assert_eq!(asker.join().unwrap(), Some(Some(vec![7])));
        worker.join().unwrap();
        assert!(job.take().is_none(), "taken once");
        let job = Job::new("x");
        job.run(|| panic!("a broken picture"));
        assert!(job.take().is_none(), "failed: the asker makes it, and reports what is wrong");
    }
}
