//! Without AI talk (-NoCloud, no key) no model speaks for her, so every event the street plays must bring her own words
//! with it: before, a refusal to be closer (攻略 R2 #5), a gift taken (#12) and becoming his friend (#22) were a notice
//! alone while the box kept her last line. Each situation goes through the shipped rules and text tables the game uses.
use ok_rules::Rules;
use serde_json::{json, Value};
use std::path::PathBuf;

fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../Content/IndependentResources/StreetSocialData")
}

fn ask(rules: &Rules, v: Value) -> Value {
    serde_json::from_str(&rules.eval(&v.to_string()).unwrap()).unwrap()
}

/// The words she says in the answer, checked as a player would see them: there, a sentence, not a message id.
fn says(situation: &str, answer: &Value, missing: &mut Vec<String>) {
    let line = answer["line"].as_str().unwrap_or("");
    if line.trim().is_empty() || line.starts_with("event_line.") || !answer["reaction"].is_object() {
        missing.push(format!("{situation}: line={line:?} reaction={}", answer["reaction"]));
    }
}

#[test]
fn she_says_something_at_every_event_without_ai_talk() {
    let dir = data_dir();
    if !dir.join("catalogue.json").exists() {
        return;
    }
    let rules = Rules::open("{}").unwrap();
    ask(&rules, json!({"kind": "talk_load", "catalogue": dir.join("catalogue.json").to_string_lossy()}));
    let mut missing = Vec::new();
    for lang in ["zh-CN", "zh-TW", "en"] {
        for seed in [0u64, 1] {
            // #5: asked to be closer, his charm under her resistance (chance 0): refused.
            for stage in ["stranger", "friend"] {
                let a = ask(&rules, json!({"kind": "heroine_private", "lang": lang, "seed": seed, "charm": 0, "roll": 0.99,
                    "relation": {"id": "a", "stage": stage, "favor": 10}, "profile": {"traits": {"charm_resistance": 80}}, "name": "小美", "place": "", "hours": 20.0}));
                assert_eq!(a["yes"], false, "{lang} {stage}: refused: {a}");
                says(&format!("{lang} seed{seed} 被拒更亲密 {stage}"), &a, &mut missing);
            }
            // #12: a gift held out, taken or turned down.
            for stage in ["stranger", "friend", "lover"] {
                for option in ["accept", "decline"] {
                    let a = ask(&rules, json!({"kind": "gift_settle", "lang": lang, "seed": seed, "item": "snk_gift_box", "option": option, "score": 0.3,
                        "relation": {"id": "a", "stage": stage, "favor": 20, "day": 1}}));
                    says(&format!("{lang} seed{seed} 送礼{option} {stage}"), &a, &mut missing);
                }
            }
            // #22: her favor reached her stranger cap: his friend now.
            let a = ask(&rules, json!({"kind": "auto_friendship", "lang": lang, "seed": seed,
                "relation": {"id": "a", "stage": "stranger", "favor": 100, "stranger_cap": 54, "talks_remaining": 5}}));
            assert_eq!(a["friend"], true, "{lang}: friends at her cap: {a}");
            says(&format!("{lang} seed{seed} 升为朋友"), &a, &mut missing);
        }
    }
    assert!(missing.is_empty(), "she says nothing in {} situation(s):\n{}", missing.len(), missing.join("\n"));
}

/// Two words for each so it is not one stock line, and none shared between events.
#[test]
fn event_lines_vary_and_do_not_repeat_across_events() {
    let _rules = Rules::open("{}").unwrap();
    let mut seen = std::collections::HashMap::new();
    for event in ok_rules::motions::SPOKEN_EVENTS {
        for stage in ["stranger", "friend", "lover"] {
            let a = ok_rules::motions::event_line(event, stage, 0).unwrap();
            let b = ok_rules::motions::event_line(event, stage, 1).unwrap();
            assert_ne!(a, b, "{event} {stage}: two lines");
            for id in [a, b] {
                if let Some(other) = seen.insert(id, event) {
                    assert_eq!(other, event, "{id} used by {other} and {event}");
                }
            }
        }
    }
}
