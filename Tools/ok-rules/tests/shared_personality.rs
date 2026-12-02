//! Heroines of one personality share all of its lines (三月七, 早瀬ユウカ and 安可: personality 8, 246 lines, 58 topic
//! branches; 胡桃 and 爱丽丝: personality 9), so with no AI talk two of them said the very same thing in the same moment
//! (攻略 R2 #10). Each now says her own share first (talk.rs prefer_share). Over the shipped catalogue:
//! - where a moment has at least as many lines (or topic questions) as the heroines sharing, no two say the same;
//! - where it has fewer, they may, but nobody is left with nothing to say.
use ok_rules::Rules;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../Content/IndependentResources/StreetSocialData")
}

fn ask(rules: &Rules, v: &Value) -> Value {
    serde_json::from_str(&rules.eval(&v.to_string()).unwrap()).unwrap()
}

fn profile(name: &str) -> Value {
    for e in std::fs::read_dir(data_dir().join("Profiles")).unwrap() {
        let p: Value = serde_json::from_str(&std::fs::read_to_string(e.unwrap().path()).unwrap()).unwrap();
        if p["display_name"] == name {
            return p;
        }
    }
    json!({})
}

/// What she says first in a moment: the node, or the topic question (branch) for a topic, and how many there were.
fn said(a: &Value) -> Option<(String, u64)> {
    let what = a["branch"].as_str().or_else(|| a["node"].as_str()).or_else(|| a["pick"].as_str().filter(|s| !s.is_empty()))?;
    Some((what.to_string(), a["candidates"].as_u64().unwrap_or(0)))
}

#[test]
fn heroines_of_one_personality_say_different_things_and_none_says_nothing() {
    let runtime = data_dir().join("RuntimeV5");
    if !runtime.join("catalogue.json").exists() {
        return;
    }
    let rules = Rules::open("{}").unwrap();
    ask(&rules, &json!({"kind": "talk_load", "catalogue": runtime.join("catalogue.json").to_string_lossy(), "topics": runtime.join("topics.json").to_string_lossy()}));
    // The shipped cast's groups (selection: 三月七, 早濑优香, 安可 = 8; 胡桃, 爱丽丝 = 9), then every personality in groups
    // of two, three and five (five: so that a moment with two or three lines leaves the last heroines without a share of their own).
    let mut groups: Vec<(i32, Vec<(String, Value)>)> = vec![
        (8, ["小七", "早濑优香", "安可"].iter().map(|n| (n.to_string(), profile(n))).collect()),
        (9, ["胡桃", "Alice"].iter().map(|n| (n.to_string(), profile(n))).collect()),
    ];
    for p in 0..40 {
        for m in [2, 3, 5] {
            groups.push((p, (0..m).map(|k| (format!("p{p}#{k}"), json!({}))).collect()));
        }
    }
    let (mut same, mut nothing, mut checked, mut few, mut short, mut cast_few, mut upward) = (Vec::new(), Vec::new(), 0, 0, 0, Vec::new(), Vec::new());
    // What the shipped cast says (nodes and topic questions): every line of ours must be among them.
    let mut cast_said = BTreeSet::new();
    // A topic of ours the cast dislikes (she would always turn it down): written for what the three like.
    let mut sour = Vec::new();
    for (p, members) in &groups {
        let m = members.len();
        for stage in ["stranger", "friend", "lover"] {
            for (category, talks) in [("greeting", 5), ("daily", 5), ("romance", 5), ("intimacy", 5), ("farewell", 0), ("farewell", 2), ("farewell", 5), ("first_greeting", 5)] {
                for seed in [1, 7, 42] {
                    let ask_for = |share: Value, prof: &Value, last: &(String, String)| {
                        let relation = json!({"id": "x", "stage": stage, "favor": 30, "talks_remaining": talks});
                        if category == "first_greeting" {
                            ask(&rules, &json!({"kind": "talk_lines", "category": "greeting", "personality": p.to_string(), "personality_id": p, "relation": relation, "budget": 5, "profile": prof, "share": share}))
                        } else {
                            ask(&rules, &json!({"kind": "talk_topic", "category": category, "personality": p.to_string(), "personality_id": p, "relation": relation, "budget": 5, "profile": prof, "seed": seed, "share": share, "previous_node": last.0, "last_branch": last.1}))
                        }
                    };
                    // Alone (no one shares): whether there is anything to say here at all.
                    let alone = said(&ask_for(json!({"index": 0, "of": 1}), &members[0].1, &(String::new(), String::new())));
                    let Some((_, candidates)) = alone else { continue };
                    let mut lines: BTreeMap<String, Vec<String>> = BTreeMap::new();
                    let mut shared = 0u64;
                    // As in the street: one after another, each told what the one before said (the scene keeps the last
                    // line and question, whoever said them: previous_node, last_branch).
                    let mut last = (String::new(), String::new());
                    for (k, (name, prof)) in members.iter().enumerate() {
                        // A crash (an empty choice picked from) is nothing to say, too.
                        let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ask_for(json!({"index": k, "of": m}), prof, &last)));
                        let answer = answer.ok();
                        if let Some(a) = answer.as_ref() {
                            last = (a["node"].as_str().unwrap_or("").to_string(), a["branch"].as_str().unwrap_or("").to_string());
                        }
                        if !name.starts_with('p') {
                            for k in ["node", "branch"] {
                                if let Some(s) = answer.as_ref().and_then(|a| a[k].as_str()) {
                                    cast_said.insert(s.to_string());
                                    if k == "branch" && s.starts_with("street_") && answer.as_ref().unwrap()["mood"] == "disliked" {
                                        sour.push(format!("{name}（{stage}，{category}）{s} 话题类别 {}", answer.as_ref().unwrap()["topic_category"]));
                                    }
                                }
                            }
                        }
                        // A farewell borrowed from another stage: only from a lower one (a lover may say a friend's goodbye).
                        if let Some(from) = answer.as_ref().and_then(|a| a["from_stage"].as_str()) {
                            let rank = |s: &str| ["stranger", "friend", "lover"].iter().position(|x| *x == s).unwrap_or(9);
                            if rank(from) > rank(stage) {
                                upward.push(format!("{name}（性格 {p}，{stage}，{category}）借到 {from} 的 {}", answer.as_ref().unwrap()["node"].as_str().unwrap_or("")));
                            }
                        }
                        match answer.as_ref().and_then(said) {
                            Some((what, c)) => {
                                // What the group had to choose from (a farewell may borrow a lower stage's when shared).
                                shared = shared.max(c);
                                lines.entry(what).or_default().push(name.clone());
                            }
                            None => nothing.push(format!("{name}（性格 {p}，{stage}，{category}）无话可说，独自一人时有 {candidates} 句")),
                        }
                    }
                    checked += 1;
                    let candidates = shared.max(candidates);
                    if (candidates as usize) < m {
                        if !members[0].0.starts_with('p') {
                            let names: Vec<&str> = members.iter().map(|(n, _)| n.as_str()).collect();
                            cast_few.push(format!("{}：{stage}，{category}（剩 {talks} 次），候选 {candidates} 句", names.join("、")));
                        }
                        few += 1;
                        short += usize::from(candidates >= 2);
                        continue;
                    }
                    for (what, who) in lines {
                        if who.len() > 1 {
                            same.push(format!("{}（性格 {p}，{stage}，{category}，seed {seed}，候选 {candidates}）都说 {what}", who.join("、")));
                        }
                    }
                }
            }
        }
    }
    // Where the shipped cast still may say the same (fewer lines than heroines): printed for the record.
    cast_few.sort();
    cast_few.dedup();
    eprintln!("the cast may still say the same in {} moment(s):\n{}", cast_few.len(), cast_few.join("\n"));
    // The shipped cast: in every moment, at least as many lines (or topic questions) as the heroines sharing them
    // (攻略 R2 #10: goodbyes at every stage and the strangers' everyday topics, with lines of our own where the original
    // has too few).
    assert!(cast_few.is_empty(), "the cast has fewer lines than heroines in {} moment(s):\n{}", cast_few.len(), cast_few.join("\n"));
    // Every line of ours is said by them (a goodbye) or asked (the topic): none is dead weight.
    let ours = ok_rules::talk::street_lines().unwrap();
    let mut unsaid: Vec<String> = Vec::new();
    for n in ours["nodes"].as_array().unwrap().iter().filter(|n| n["category"] == "farewell") {
        let id = n["id"].as_str().unwrap();
        if !cast_said.contains(id) {
            unsaid.push(id.to_string());
        }
    }
    for b in ours["branches"].as_array().unwrap() {
        let id = b["id"].as_str().unwrap();
        if !cast_said.contains(id) {
            unsaid.push(id.to_string());
        }
    }
    assert!(unsaid.is_empty(), "lines of ours the cast never says: {unsaid:?}");
    assert!(sour.is_empty(), "a topic of ours the cast dislikes: {sour:?}");
    // Their words in every language of the street (Localization/<lang>/street_lines.toml), by the node's text_key.
    let texts = ok_rules::locale::Texts::builtin();
    let mut wordless = Vec::new();
    for n in ours["nodes"].as_array().unwrap() {
        let key = n["text_key"].as_str().unwrap_or("");
        for lang in ok_rules::locale::LANGS {
            if texts.own(lang, key).is_none_or(|s| s.trim().is_empty()) {
                wordless.push(format!("{} {lang}", n["id"].as_str().unwrap_or("")));
            }
        }
    }
    assert!(wordless.is_empty(), "lines of ours without words: {wordless:?}");
    // Moments with fewer lines than heroines, some of them with two or more: the later heroines have no share of their own.
    assert!(checked > 1000 && few > 0 && short > 0, "moments checked {checked}, with fewer lines than heroines {few}, of them with two or more {short}");
    upward.sort();
    upward.dedup();
    assert!(upward.is_empty(), "{} farewell(s) borrowed from a higher stage:\n{}", upward.len(), upward.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
    assert!(nothing.is_empty(), "{} heroine(s) left with nothing to say:\n{}", nothing.len(), nothing.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
    same.sort();
    same.dedup();
    assert!(same.is_empty(), "{} moment(s) where two of one personality say the same:\n{}", same.len(), same.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}
