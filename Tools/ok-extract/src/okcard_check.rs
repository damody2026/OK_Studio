//! An OK card just saved, opened from itself alone, for the reader to say what it lacks (2026-12-24).
//!
//! The reader makes the card in its own process and called it done: a question the conversion did not record is
//! answered there by what that process has in memory, so only another process can tell (KK_103523 was reported as
//! converted and lacked two answers). The CLI's `card` and `cards` check the same way before they write
//! (`oklib::check_made_card`); here the file is written already and stays, so what comes back is what is missing, by
//! outfit and part, in the words' ids (`reader.extract`... belong to the caller).
use std::collections::BTreeMap;
use std::path::Path;

/// What one outfit lacks: parts (`outfit_gaps`' names; "hair", "face", "accessory"), how many other answers.
#[derive(Default, Debug, PartialEq, serde::Serialize)]
pub struct Lack { pub parts: Vec<String>, pub other: usize }

#[derive(Debug, serde::Serialize)]
pub struct Report {
    /// "opens" | "lacks" | "other" (not a card that stands alone) | "unchecked" (`why`: it could not be looked at)
    pub state: &'static str,
    pub outfits: BTreeMap<i32, Lack>,
    pub why: String,
}

fn unchecked(why: impl Into<String>) -> Report { Report { state: "unchecked", outfits: BTreeMap::new(), why: why.into() } }

/// The part a list category dresses.
fn part(category: i32) -> Option<&'static str> {
    Some(match category {
        101..=104 => "hair",
        105 => "top", 106 => "bottom", 107 => "bra", 108 => "shorts", 109 => "gloves", 110 => "pantyhose", 111 => "socks",
        112 | 113 => "shoes_outer",
        120..=130 => "accessory",
        200..=212 => "top",
        400..=430 => "face",
        _ => return None,
    })
}

/// `strict-check`'s error line, by outfit. A part is said once however many states of dress ask for it.
fn read(error: &str) -> BTreeMap<i32, Lack> {
    let mut out: BTreeMap<i32, (Lack, std::collections::BTreeSet<String>)> = BTreeMap::new();
    for piece in error.split(" | ") {
        let Some(outfit) = piece.split("outfit ").nth(1).and_then(|s| s.split(|c: char| !c.is_ascii_digit()).next()?.parse::<i32>().ok()) else { continue };
        let (lack, seen) = out.entry(outfit).or_default();
        let gaps = piece.split_once("completes it): ").map(|(_, g)| g).unwrap_or("");
        let mut any = false;
        for gap in gaps.split("; ").map(str::trim).filter(|g| !g.is_empty() && *g != "...") {
            any = true;
            if !seen.insert(gap.to_owned()) { continue; }
            let mut words = gap.split_whitespace();
            let known = (words.next() == Some("okLt") && matches!(words.next(), Some("cat" | "cat-slot")))
                .then(|| words.next()?.parse::<i32>().ok()).flatten().and_then(part);
            match known { Some(p) => if !lack.parts.iter().any(|x| x == p) { lack.parts.push(p.into()) }, None => lack.other += 1 }
        }
        // Said once too: the same reason comes back for each state of dress ("outfit 0 clothes [1, ...]: reason").
        if !any && seen.insert(piece.split_once(": ").map_or(piece, |(_, r)| r).to_owned()) { lack.other += 1; }	// it does not open at all, for another reason
    }
    out.into_iter().map(|(o, (l, _))| (o, l)).collect()
}

/// Opens every outfit of `card` from itself and the shared resources, in a process of its own that gives way to
/// everything else (below normal priority, few threads). Takes as long as the opens do: not on the game thread.
pub fn check(card: &Path) -> Report {
    let Some(lib) = crate::oklib::configured_library() else { return unchecked("no base library") };
    let bytes = match std::fs::read(card) { Ok(b) => b, Err(e) => return unchecked(e.to_string()) };
    if !crate::oklib::is_library_card(card) { return Report { state: "other", ..unchecked("not an OK card") }; }
    // A child kept dependent opens through her parents' cards: she is not one card, and where she is made says so.
    if crate::breed::is_dependent(&bytes) { return Report { state: "other", ..unchecked("depends on her parents") }; }
    drop(bytes);
    let exe = match crate::oklib::ok_extract_exe(&lib) { Ok(e) => e, Err(e) => return unchecked(e) };
    let threads = (crate::cpu_threads() / 4).clamp(1, 3);
    let mut command = std::process::Command::new(exe);
    command.arg("X:/NoGame").arg("--oklib").arg("strict-check").arg(&lib).arg(card)
        .env("RAYON_NUM_THREADS", threads.to_string()).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)] { use std::os::windows::process::CommandExt; command.creation_flags(0x0800_0000 | 0x0000_4000); } // no window, below normal
    let run = match command.output() { Ok(r) => r, Err(e) => return unchecked(e.to_string()) };
    let text = String::from_utf8_lossy(&run.stdout);
    let Some(line) = text.lines().find(|l| l.starts_with("OKSTRICT ")) else { return unchecked(format!("strict-check said nothing ({})", run.status)) };
    if line.starts_with("OKSTRICT ok") { return Report { state: "opens", outfits: BTreeMap::new(), why: String::new() }; }
    Report { state: "lacks", outfits: read(line), why: line.chars().take(3000).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The error's own words (`okstrict::failure`, joined by `open_outfits_reporting`). Reverse: change either's
    /// wording and nothing is recognised.
    #[test]
    fn what_a_card_lacks_is_read_by_outfit_and_part() {
        let gaps = |g: &[&str]| crate::okstrict::failure(Path::new("x.png"), &g.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        let line = format!("OKSTRICT error\tx.png\tstrict open failed: {}", [
            format!("outfit 0: {}", gaps(&["okLt cat 105 343", "okLt me-shader A/b", "okLt cat-slot 123 1 100000001"])),
            format!("outfit 0: {}", gaps(&["okLt cat 105 343", "okLt me-shader A/b"])),
            format!("outfit 3: {}", gaps(&["okLt cat 101 7"])),
            "outfit 4: the card is not whole".to_string(), "outfit 4 clothes [1, 1]: the card is not whole".to_string()].join(" | "));
        let got = read(&line);
        assert_eq!(got[&0], Lack { parts: vec!["top".into(), "accessory".into()], other: 1 });
        assert_eq!(got[&3], Lack { parts: vec!["hair".into()], other: 0 });
        assert_eq!(got[&4], Lack { parts: vec![], other: 1 });
        assert_eq!(got.len(), 3);
    }

    /// A real OK card opens from itself; the same card without its answers (`okLt`) is said to lack something, and a
    /// picture is not called wrong. `OK_CHECK_CARD`: an OK card with mods.
    #[test]
    #[ignore = "OK_CHECK_CARD=<OK card with mods> and a built ok-extract.exe"]
    fn a_card_without_its_answers_is_said_to_lack_them() {
        crate::test_support::library();
        let card = std::path::PathBuf::from(std::env::var("OK_CHECK_CARD").expect("OK_CHECK_CARD"));
        let whole = check(&card);
        assert_eq!(whole.state, "opens", "{whole:?}");
        let bytes = std::fs::read(&card).unwrap();
        let (mut out, mut pos) = (bytes[..8].to_vec(), 8);
        while pos + 12 <= bytes.len() {
            let n = u32::from_be_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize + 12;
            if &bytes[pos + 4..pos + 8] != crate::tree_answers::CHUNK { out.extend_from_slice(&bytes[pos..pos + n]); }
            let last = &bytes[pos + 4..pos + 8] == b"IEND";
            pos += n;
            if last { break; }
        }
        out.extend_from_slice(&bytes[pos..]); // the character follows the picture
        assert!(out.len() < bytes.len(), "the card has answers to take out");
        let bare = std::env::temp_dir().join(format!("okcheck_bare_{}.png", std::process::id()));
        std::fs::write(&bare, &out).unwrap();
        let bare_report = check(&bare);
        let _ = std::fs::remove_file(&bare);
        println!("CHECK {}", serde_json::to_string(&bare_report).unwrap());
        assert_eq!(bare_report.state, "lacks");
        assert!(!bare_report.outfits.is_empty());
    }
}