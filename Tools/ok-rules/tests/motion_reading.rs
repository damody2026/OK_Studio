//! Guarding the Chinese readings of the original motion names against Traditional characters leaking into the
//! Simplified ones. The readings themselves live on the C++ side (`Source/OpenKoikatsu/OKMotionLabelZh.cpp`'s
//! `GPhrases`, Japanese -> Traditional / Simplified); this is where `zhconv` is, so this is where the check can be a
//! real one rather than a list of characters someone remembered to write down.
//!
//! What is NOT checked here: that the Simplified column is the character-by-character conversion of the Traditional
//! one. It deliberately is not -- 桌球／乒乓球, 烏克麗麗／尤克里里, 自動販賣機／自动售货机 are different words, not
//! different spellings, and a guard built on `zhconv(zh) == cn` would demand the wrong one (measured 2026-12-01).
//! Word choice is the table's job and a human's call. Script is not:
//!
//!   * `simplified_column_carries_no_traditional_character` -- whatever word a row picks, its Simplified column must
//!     be written in Simplified characters.
//!   * `no_traditional_character_survives_into_a_simplified_reading` -- the readings the phrase walk produces for the
//!     names that actually reach the screen must carry no Traditional character either. This is the one that sees a
//!     word which never entered the table at all: `OKMotionLabelFromPhrases` copies what it cannot match, so
//!     `立ち愛撫` came out as `站立愛撫` in BOTH scripts while every row in the table was correct -- which is exactly
//!     why `OpenKoikatsu.Motion.SimplifiedColumn`, that only looks at the table, saw nothing (Docs/ERROR_LOG.md).

use std::path::{Path, PathBuf};

/// The repository root, from this crate's own directory.
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap_or_else(|_| PathBuf::from("."))
}

/// `GPhrases` as (Japanese, Traditional, Simplified). Read out of the C++ source, which is the one place the table
/// exists; a parser here beats a second copy that can drift.
fn phrases() -> Vec<(String, String, String)> {
    let path = repo_root().join("Source/OpenKoikatsu/OKMotionLabelZh.cpp");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if !line.starts_with("{TEXT(\"") { continue; }
        let fields: Vec<&str> = line.split("TEXT(\"").skip(1).map(|f| f.split("\")").next().unwrap_or("")).collect();
        if fields.len() >= 3 { out.push((fields[0].to_owned(), fields[1].to_owned(), fields[2].to_owned())); }
    }
    out
}

/// The reading of one source name, the way `OKMotionLabelFromPhrases` writes it: longest row first at each
/// position, and a character no row matches is copied as it stands. The copying is the point of the second test.
fn reading(table: &[(String, String, String)], source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::new();
    let mut at = 0usize;
    while at < chars.len() {
        let rest: String = chars[at..].iter().collect();
        let hit = table.iter().filter(|(ja, _, _)| rest.starts_with(ja.as_str()))
            .max_by_key(|(ja, _, _)| ja.chars().count());
        match hit {
            Some((ja, _, cn)) => { out.push_str(cn); at += ja.chars().count(); }
            None => { out.push(chars[at]); at += 1; }
        }
    }
    out
}

/// Every `"name"` in a JSON file, without pulling in a parser: the corpora are flat dumps of the original
/// catalogues. Missing files (original data, not in git) give nothing rather than failing.
fn names_in(relative: &str) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(repo_root().join(relative)) else { return Vec::new() };
    text.split("\"name\"").skip(1).filter_map(|raw| raw.split('"').nth(1).map(str::to_owned))
        .filter(|n| !n.is_empty()).collect()
}

/// The names that reach the screen: the H scene's poses and the Studio animation catalogue (the pair list).
fn screen_names() -> Vec<String> {
    let mut all = names_in("Content/IndependentResources/StreetSocialData/h_poses.json");
    all.extend(names_in("Content/IndependentResources/base_v1/studio_anims.json"));
    all.sort();
    all.dedup();
    all
}

/// The Japanese kana a reading must not keep: hiragana, katakana (including the prolonged sound mark ー) and the
/// halfwidth katakana. Kanji are deliberately NOT in here -- a Chinese reading is written in Han characters, so the
/// script check above is what catches a wrong one; kana is the thing that can only be untranslated Japanese left on
/// screen.
///
/// U+30FB KATAKANA MIDDLE DOT is excluded on purpose: it is a separator, and the Chinese readings keep it
/// (「椅子・桌子」, 「走路・跑步」). Leaving it in made the check name 6 rows that were perfectly translated.
fn kana(c: char) -> bool {
    matches!(c, '\u{3041}'..='\u{309F}' | '\u{30A0}'..='\u{30FA}' | '\u{30FC}'..='\u{30FF}' | '\u{FF66}'..='\u{FF9D}')
}

#[test]
fn no_kana_survives_into_a_reading() {
    // 2026-12-01 scan, item 6: the 3P pose names reached the screen as 「W口交入れ替え」, 「足交＆手交入れ替え」 --
    // the front half translated and 入れ替え copied straight through. The Traditional/Simplified guards above cannot
    // see it: kana is in neither script, and `zhconv` leaves it alone, so a name half in Japanese reads as "correct".
    let names = screen_names();
    if names.is_empty() { return; } // no original data on this machine
    let table = phrases();
    let mut left: Vec<String> = names.iter()
        .map(|name| (name, reading(&table, name)))
        .filter(|(_, said)| said.chars().any(kana))
        .map(|(name, said)| {
            let kept: String = said.chars().filter(|c| kana(*c)).collect();
            format!("{name} reads as {said} (kana left: {kept})")
        })
        .collect();
    left.sort();
    left.dedup();
    assert!(left.is_empty(), "{} names whose reading still carries Japanese kana \
        (the phrase table has no row for that word, so it was copied as it stands):\n{}",
        left.len(), left.join("\n"));
}

/// The negative test for the one above: a reading that does carry kana has to be seen. Without this, a check that
/// never fires and a check that cannot fire look the same (AGENTS.md).
#[test]
fn the_kana_check_sees_kana() {
    let table = vec![("W口交".to_owned(), "W口交".to_owned(), "W口交".to_owned())];
    // 入れ替え has no row, so the walk copies it -- exactly how the real names came out.
    let said = reading(&table, "W口交入れ替え");
    assert!(said.chars().any(kana), "{said} should still have kana in it");
    assert!(!reading(&table, "W口交").chars().any(kana), "a fully translated name must not trip the check");
}

#[test]
fn simplified_column_carries_no_traditional_character() {
    let table = phrases();
    assert!(table.len() > 500, "the phrase table did not parse ({} rows)", table.len());
    let wrong: Vec<String> = table.iter()
        .filter(|(_, _, cn)| zhconv::zhconv(cn, zhconv::Variant::ZhCN) != **cn)
        .map(|(ja, _, cn)| format!("{ja}: {cn}, should be {}", zhconv::zhconv(cn, zhconv::Variant::ZhCN)))
        .collect();
    assert!(wrong.is_empty(), "rows whose Simplified column is not written in Simplified characters:\n{}",
        wrong.join("\n"));
}

#[test]
fn no_traditional_character_survives_into_a_simplified_reading() {
    let names = screen_names();
    if names.is_empty() { return; } // no original data on this machine
    let table = phrases();
    let mut leaked: Vec<String> = names.iter()
        .map(|name| (name, reading(&table, name)))
        .filter(|(_, said)| zhconv::zhconv(said, zhconv::Variant::ZhCN) != *said)
        .map(|(name, said)| format!("{name} reads as {said}, should be {}",
            zhconv::zhconv(&said, zhconv::Variant::ZhCN)))
        .collect();
    leaked.sort();
    leaked.dedup();
    assert!(leaked.is_empty(), "{} names whose Simplified reading still carries Traditional characters \
        (a word the phrase table has no row for is copied as it stands):\n{}", leaked.len(), leaked.join("\n"));
}
