//! A romance answer that turns him down gains no favor (攻略 R2 #2, cut 15). The original rows give a refused romance
//! answer +2 (stranger) or +5 (friend, lover): 胡桃's 「嗯嗯，讨厌。优柔寡断的男人靠不住嘛」 took her 17 → 19, and 三月七 and
//! 安可 rose by 2 on theirs, so the words and the number said opposite things. Over the shipped catalogue, every
//! personality, stage and roll: a stranger's refused romance answer's favor is ≤ 0, while accepted answers still gain
//! and a friend's or a lover's `failure` keeps the original value (that role holds fond lines too; the data has no
//! column for the tone, so the stage is the stopgap).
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

#[test]
fn a_refused_romance_answer_gains_no_favor() {
    let runtime = data_dir().join("RuntimeV5");
    if !runtime.join("catalogue.json").exists() {
        return;
    }
    // The line's words, to name what she said with the number it gave.
    let catalogue: Value = serde_json::from_str(&std::fs::read_to_string(runtime.join("catalogue.json")).unwrap()).unwrap();
    let nodes = catalogue.get("nodes").unwrap_or(&catalogue);
    let text: BTreeMap<String, String> = nodes
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| Some((n["id"].as_str()?.to_string(), n["text_zh"].as_str().unwrap_or("").to_string())))
        .collect();
    let rules = Rules::open("{}").unwrap();
    ask(&rules, &json!({"kind": "talk_load", "catalogue": runtime.join("catalogue.json").to_string_lossy(), "topics": runtime.join("topics.json").to_string_lossy()}));
    let (mut bad, mut refused, mut gained, mut kept) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for p in 0..40 {
        for stage in ["stranger", "friend", "lover"] {
            for favor in [0, 30, 90] {
                for seed in 0..60 {
                    let relation = json!({"id": "x", "stage": stage, "favor": favor, "talks_remaining": 5});
                    let a = ask(&rules, &json!({"kind": "talk_topic", "category": "romance", "personality": p.to_string(), "personality_id": p, "relation": relation, "budget": 5, "profile": {}, "seed": seed}));
                    let (Some(node), Some(role)) = (a["node"].as_str(), a["role"].as_str()) else { continue };
                    if a["branch"].as_str().is_none() {
                        continue;
                    }
                    let f = a["effect"]["favor"].as_f64().unwrap_or(0.0);
                    if (role == "failure" || role == "no_interested") && stage != "stranger" {
                        // A friend's or a lover's `failure` keeps the original value: many of them are fond, not cold.
                        if f > 0.0 {
                            kept.insert(node.to_string());
                        }
                    } else if role == "failure" || role == "no_interested" {
                        refused.insert(node.to_string());
                        if f > 0.0 {
                            bad.insert(format!("性格 {p} {stage}：{node} {}（{role}）好感 +{f}", text.get(node).map(String::as_str).unwrap_or("")));
                        }
                    } else if f > 0.0 {
                        gained.insert(node.to_string());
                    }
                }
            }
        }
    }
    // Not a test of nothing: refusals were reached, and accepted answers still move her.
    assert!(refused.len() >= 20, "只碰到 {} 句被拒绝的恋爱回答，守门没覆盖到", refused.len());
    assert!(!gained.is_empty(), "接受的恋爱回答也不加好感了：改过头");
    assert!(kept.len() >= 100, "朋友／恋人阶段的 failure 回答只剩 {} 句保留原作的好感：改过头（那些多是亲昵的话）", kept.len());
    assert!(bad.is_empty(), "被拒绝的恋爱回答还在加好感（{} 句）：\n{}", bad.len(), bad.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
}
