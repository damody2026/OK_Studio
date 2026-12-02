//! The narration under a topic says how she took what she talked about by her profile (talk.rs said_topic, topic_mood):
//! "talking of the outdoors, she seemed lukewarm". The line before it must not say the opposite: 安可 dislikes the
//! outdoors (topic_dislikes [0]) and answered "walking round this island" with relish, a success (+3), the personality's
//! shared line (攻略 R2 #9). Every heroine profile shipped, every personality's topic branches, every stage: a happy
//! answer never comes with "she seemed lukewarm".
use ok_rules::Rules;
use serde_json::{json, Value};
use std::path::PathBuf;

fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../Content/IndependentResources/StreetSocialData")
}

fn ask(rules: &Rules, v: &Value) -> Value {
    serde_json::from_str(&rules.eval(&v.to_string()).unwrap()).unwrap()
}

#[test]
fn a_happy_answer_is_never_about_a_topic_she_dislikes() {
    let dir = data_dir();
    let runtime = dir.join("RuntimeV5");
    if !runtime.join("catalogue.json").exists() {
        return;
    }
    let rules = Rules::open("{}").unwrap();
    let loaded = ask(&rules, &json!({"kind": "talk_load", "catalogue": runtime.join("catalogue.json").to_string_lossy(), "topics": runtime.join("topics.json").to_string_lossy()}));
    assert!(loaded["nodes"].as_u64().unwrap_or(0) > 1000, "{loaded}");
    let mut profiles = Vec::new();
    for e in std::fs::read_dir(dir.join("Profiles")).unwrap() {
        let p: Value = serde_json::from_str(&std::fs::read_to_string(e.unwrap().path()).unwrap()).unwrap();
        if p["tastes"]["topic_dislikes"].as_array().is_some_and(|a| !a.is_empty()) {
            profiles.push(p);
        }
    }
    assert!(profiles.len() >= 5, "the heroine profiles with topic dislikes");
    let (mut wrong, mut asked, mut happy_disliked_topic_seen) = (Vec::new(), 0, 0);
    for personality in 0..40 {
        for p in &profiles {
            let name = p["display_name"].as_str().unwrap_or("?");
            for stage in ["stranger", "friend", "lover"] {
                for category in ["daily", "romance"] {
                    for seed in 0..60 {
                        let a = ask(&rules, &json!({"kind": "talk_topic", "category": category, "personality": personality.to_string(), "personality_id": personality,
                            "relation": {"id": "x", "stage": stage, "favor": 30, "talks_remaining": 5}, "budget": 5, "profile": p, "seed": seed}));
                        if a["branch"].is_null() {
                            break;
                        }
                        asked += 1;
                        if a["role"] == "success" && a["mood"] == "disliked" {
                            wrong.push(format!("{name}（性格 {personality}，{stage}，{category}）{} → {}：成功回答却「兴致不高」（话题 {}）", a["branch"], a["node"], a["topic_category"]));
                        }
                        if a["mood"] == "disliked" {
                            happy_disliked_topic_seen += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(asked > 1000 && happy_disliked_topic_seen > 0, "the topics were asked ({asked}) and some were about a topic she dislikes ({happy_disliked_topic_seen})");
    wrong.sort();
    wrong.dedup();
    assert!(wrong.is_empty(), "{} answer(s) say the opposite of the narration:\n{}", wrong.len(), wrong.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
}

/// The case seen in play: 安可 (personality 8, dislikes the outdoors) asked "is there anything you are hooked on?"
/// (p8_s0_Talk_c0_k17): never "walking round this island" (p8_r18_daily, outdoors) as her happy answer.
#[test]
fn anka_is_not_hooked_on_walking() {
    let dir = data_dir();
    let runtime = dir.join("RuntimeV5");
    if !runtime.join("catalogue.json").exists() {
        return;
    }
    let rules = Rules::open("{}").unwrap();
    ask(&rules, &json!({"kind": "talk_load", "catalogue": runtime.join("catalogue.json").to_string_lossy(), "topics": runtime.join("topics.json").to_string_lossy()}));
    let anka = json!({"display_name": "安可", "tastes": {"topic_dislikes": [0]}});
    let (mut k17, mut walking) = (0, 0);
    for seed in 0..2000 {
        let a = ask(&rules, &json!({"kind": "talk_topic", "category": "daily", "personality": "8", "personality_id": 8,
            "relation": {"id": "x", "stage": "stranger", "favor": 30, "talks_remaining": 5}, "budget": 5, "profile": anka, "seed": seed}));
        if a["branch"] == "p8_s0_Talk_c0_k17" {
            k17 += 1;
            if a["node"] == "p8_r18_daily" {
                walking += 1;
            }
        }
    }
    assert!(k17 > 0, "the question came up");
    assert_eq!(walking, 0, "安可 answered \"walking round this island\" {walking} of {k17} times");
}
