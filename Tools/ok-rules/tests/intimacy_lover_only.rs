//! Sex talk only once she is his lover (攻略 R2 #3, cut 16): 三月七, a stranger at favor 9, answered 「想了解各种各样的
//! 做爱知识」 and her lewdness rose 5. Over the shipped catalogue, every personality, favor and seed: a stranger or a
//! friend is offered no intimacy line or question at all (and is told why), while a lover still is.
use ok_rules::Rules;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../Content/IndependentResources/StreetSocialData")
}

fn ask(rules: &Rules, v: &Value) -> Value {
    serde_json::from_str(&rules.eval(&v.to_string()).unwrap()).unwrap()
}

#[test]
fn intimacy_is_offered_to_a_lover_only() {
    let runtime = data_dir().join("RuntimeV5");
    if !runtime.join("catalogue.json").exists() {
        return;
    }
    let rules = Rules::open("{}").unwrap();
    ask(&rules, &json!({"kind": "talk_load", "catalogue": runtime.join("catalogue.json").to_string_lossy(), "topics": runtime.join("topics.json").to_string_lossy()}));
    let (mut leaked, mut lover_said, mut told) = (BTreeSet::new(), 0, 0);
    for p in 0..40 {
        for stage in ["stranger", "friend", "lover"] {
            // The favor gate stays; it is not the only condition (a friend at her cap is still not a lover).
            for favor in [0, 9, 30, 90, 150] {
                for seed in [1, 7, 42] {
                    let relation = json!({"id": "x", "stage": stage, "favor": favor, "lewdness": 50, "talks_remaining": 5});
                    let a = ask(&rules, &json!({"kind": "talk_topic", "category": "intimacy", "personality": p.to_string(), "personality_id": p, "relation": relation, "budget": 5, "profile": {}, "seed": seed}));
                    let got = a["branch"].as_str().or_else(|| a["node"].as_str());
                    if stage == "lover" {
                        lover_said += got.is_some() as i32;
                    } else if let Some(what) = got {
                        leaked.insert(format!("性格 {p} {stage}（好感 {favor}）拿到性爱话题 {what}"));
                    } else if a["stage_gate"].as_str() == Some(stage) {
                        told += 1;
                    }
                }
            }
        }
    }
    assert!(leaked.is_empty(), "非恋人拿到了性爱话题（{} 次）：\n{}", leaked.len(), leaked.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
    // The gate says why (not a silent nothing), and lovers still have the talk.
    assert!(told > 0, "陌生人／朋友问性爱话题时没有说明原因");
    assert!(lover_said > 100, "恋人也几乎问不到性爱话题了（{lover_said} 次）：改过头");
}
