//! The sentences this library puts on the player's screen, in the player's language.
//!
//! Most of what `ok-extract` returns is data or a log line and stays as it is. A few things are read by a person:
//! the refusals an open or an appearance edit comes back with, which the card reader draws as a notice. Those are
//! message ids in the same tables as the rest of the reader's words
//! (`Content/IndependentResources/StreetSocialData/Localization/<lang>/ui_text.toml`, section `[reader.extract]`),
//! so they follow 設定 › 介面語言 like everything else (Docs/READER_I18N.md, Docs/RUST_SIDE_I18N_PLAN_20261129.md).
//!
//! **The language comes from the caller.** Unreal calls `ok_set_language` when the reader starts and again whenever
//! the language changes; the CLI takes `--lang`. Nothing here reads an environment variable, the system locale or a
//! path: this library is linked into someone else's program and has no business guessing what language that program
//! is showing. An unknown language, or none, means zh-TW.
//!
//! Arguments are `{name}` and nothing else -- no plural, no select. The messages here do not need them, and a real
//! ICU implementation already exists in `ok-rules` for the side that does; pulling that in for a handful of
//! sentences would put the whole rules crate inside the library the three trees link into Unreal.
use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

pub const LANGS: [&str; 3] = ["zh-TW", "zh-CN", "en"];
pub const FALLBACK: &str = "zh-TW";

/// The tables, as the repository has them at build time. A package carries its own copies for the reader to draw
/// from, but these sentences are formatted in here, so what counts is the build.
const SOURCES: [(&str, &str); 3] = [
    ("zh-TW", include_str!("../../../Content/IndependentResources/StreetSocialData/Localization/zh-TW/ui_text.toml")),
    ("zh-CN", include_str!("../../../Content/IndependentResources/StreetSocialData/Localization/zh-CN/ui_text.toml")),
    ("en", include_str!("../../../Content/IndependentResources/StreetSocialData/Localization/en/ui_text.toml")),
];

/// `reader.extract.<id>` only: the rest of the table belongs to the reader's own code, which draws it there.
const PREFIX: &str = "reader.extract.";

static LANG: RwLock<&'static str> = RwLock::new(FALLBACK);
static TABLES: OnceLock<HashMap<&'static str, HashMap<String, String>>> = OnceLock::new();

/// The language the caller says its screen is in. Unknown names fall back to zh-TW, and say so by returning false,
/// so a typo in a caller shows up instead of silently doing nothing.
pub fn set_language(lang: &str) -> bool {
    let found = LANGS.iter().find(|l| l.eq_ignore_ascii_case(lang)).copied();
    *LANG.write().unwrap() = found.unwrap_or(FALLBACK);
    found.is_some()
}

pub fn language() -> &'static str { *LANG.read().unwrap() }

fn tables() -> &'static HashMap<&'static str, HashMap<String, String>> {
    TABLES.get_or_init(|| {
        SOURCES
            .iter()
            .map(|(lang, src)| {
                let mut out = HashMap::new();
                if let Ok(toml::Value::Table(root)) = src.parse::<toml::Value>() {
                    flatten("", &toml::Value::Table(root), &mut out);
                }
                (*lang, out)
            })
            .collect()
    })
}

fn flatten(prefix: &str, v: &toml::Value, out: &mut HashMap<String, String>) {
    match v {
        toml::Value::Table(t) => {
            for (k, child) in t {
                let id = if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") };
                // Only walk into a branch that can still reach reader.extract.*: the tables are ~3,600 rows each
                // and all but a few dozen belong to the reader's own code.
                if PREFIX.starts_with(&id) || id.starts_with(PREFIX) {
                    flatten(&id, child, out);
                }
            }
        }
        toml::Value::String(s) => {
            if let Some(rest) = prefix.strip_prefix(PREFIX) {
                out.insert(rest.to_string(), s.clone());
            }
        }
        _ => {}
    }
}

/// One sentence. A language without it uses zh-TW's; an id no table has comes back as the id, so a gap shows on
/// screen instead of vanishing -- the same rule the reader's own OKReaderT follows.
pub fn t(id: &str) -> String {
    let all = tables();
    all.get(language())
        .and_then(|t| t.get(id))
        .or_else(|| all.get(FALLBACK).and_then(|t| t.get(id)))
        .cloned()
        .unwrap_or_else(|| id.to_string())
}

/// One sentence with `{name}` arguments.
pub fn m(id: &str, args: &[(&str, &str)]) -> String {
    let mut text = t(id);
    for (name, value) in args {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

/// Test-only: the ids each table carries under a prefix. `flatten` above only walks toward `reader.extract.*`
/// (the tables are ~3,600 rows each and the rest belongs to the reader's own code), so this reads the sources
/// again. It is what lets the label ids this library hands over be checked against all three tables.
#[cfg(test)]
pub(crate) fn ids_under(prefix: &str) -> HashMap<&'static str, std::collections::BTreeSet<String>> {
    fn walk(prefix: &str, v: &toml::Value, out: &mut std::collections::BTreeSet<String>) {
        match v {
            toml::Value::Table(t) => for (k, child) in t {
                walk(&if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") }, child, out);
            },
            toml::Value::String(_) => { out.insert(prefix.to_string()); }
            _ => {}
        }
    }
    SOURCES.iter().map(|(lang, src)| {
        let mut all = std::collections::BTreeSet::new();
        if let Ok(root) = src.parse::<toml::Value>() { walk("", &root, &mut all); }
        (*lang, all.into_iter().filter(|id| id.starts_with(prefix)).collect())
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_carries_the_same_extract_ids() {
        let all = tables();
        let base: std::collections::BTreeSet<_> = all[FALLBACK].keys().collect();
        assert!(!base.is_empty(), "no reader.extract.* ids in the zh-TW table");
        for lang in LANGS {
            let here: std::collections::BTreeSet<_> = all[lang].keys().collect();
            assert_eq!(here, base, "{lang} does not carry the same reader.extract.* ids as {FALLBACK}");
        }
    }

    #[test]
    fn the_same_id_reads_differently_in_each_language() {
        // The point of the whole thing: if these three ever come back equal, the language is not reaching t().
        let mut seen = Vec::new();
        for lang in LANGS {
            assert!(set_language(lang));
            seen.push(t("needs_split_pack"));
        }
        set_language(FALLBACK);
        assert_ne!(seen[0], seen[1], "zh-TW and zh-CN read the same");
        assert_ne!(seen[0], seen[2], "zh-TW and en read the same");
    }

    // One test, not three: the language is global (the caller owns it), so three tests setting it would be
    // racing each other on Rust's parallel test threads.
    #[test]
    fn the_caller_sets_the_language_and_gaps_show() {
        assert!(set_language("zh-CN"));
        assert_eq!(language(), "zh-CN");
        assert!(!set_language("klingon"), "an unknown language should say so");
        assert_eq!(language(), FALLBACK, "and fall back");

        assert_eq!(t("no.such.id.anywhere"), "no.such.id.anywhere");

        let text = m("no_abdata_wrong_folder", &[("path", "D:/Nope")]);
        assert!(text.contains("D:/Nope"), "the path did not land in the message: {text}");
        assert!(!text.contains("{path}"), "the placeholder is still there: {text}");
    }
}
