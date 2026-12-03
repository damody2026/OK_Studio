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

/// The erotic topic items (胸の話, 好きな体位 …) lie on the street like any other topic (cut 17): with only the talk
/// category closed, a stranger could still be told one and her lewdness and desire rose. Every erotic item, stage and
/// favor: not told to (and not shown in the bag of) someone not his lover, told to a lover.
#[test]
fn erotic_topic_items_are_for_a_lover_only() {
    let runtime = data_dir().join("RuntimeV5");
    if !runtime.join("catalogue.json").exists() {
        return;
    }
    let topics: Value = serde_json::from_str(&std::fs::read_to_string(runtime.join("topics.json")).unwrap()).unwrap();
    let erotic: Vec<(i64, String)> = topics["topics"].as_array().unwrap().iter().filter(|t| t["Category"] == 4).map(|t| (t["No"].as_i64().unwrap(), t["Name"].as_str().unwrap_or("").to_string())).collect();
    assert!(erotic.len() >= 5, "出货的话题里只有 {} 个色情类，守门没东西可测", erotic.len());
    let rules = Rules::open("{}").unwrap();
    ask(&rules, &json!({"kind": "talk_load", "catalogue": runtime.join("catalogue.json").to_string_lossy(), "topics": runtime.join("topics.json").to_string_lossy()}));
    let (mut leaked, mut lover_told) = (BTreeSet::new(), 0);
    for stage in ["stranger", "friend", "lover"] {
        let open = ask(&rules, &json!({"kind": "topic_open", "relation": {"id": "x", "stage": stage}}));
        let shows = open["open"].as_array().map(|a| a.iter().any(|c| c == 4)).unwrap_or(false);
        if stage != "lover" && shows {
            leaked.insert(format!("{stage}：背包里看得到色情类话题道具"));
        }
        if stage == "lover" && !shows {
            leaked.insert("lover：背包里看不到色情类话题道具（改过头）".to_string());
        }
        // The topic buttons and the menu line read "intimacy" (R2 #22): offered to a lover only, and said either way.
        match (stage, open["intimacy"].as_bool()) {
            (_, None) => {
                leaked.insert(format!("{stage}：topic_open 没有说性爱话题开不开（{open}）"));
            }
            ("lover", Some(false)) => {
                leaked.insert("lover：话题选单不给性爱话题（改过头）".to_string());
            }
            (s, Some(true)) if s != "lover" => {
                leaked.insert(format!("{s}：话题选单列出性爱话题"));
            }
            _ => {}
        }
        for favor in [0, 9, 30, 90, 150] {
            for (no, name) in &erotic {
                for asked in [None, Some(0)] {
                    let mut req = json!({"kind": "topic_effect", "answer": no, "relation": {"id": "x", "stage": stage, "favor": favor}, "profile": {}});
                    if let Some(q) = asked {
                        req["asked"] = json!(q);
                    }
                    let a = ask(&rules, &req);
                    let told = a.get("effect").is_some();
                    if stage == "lover" {
                        lover_told += told as i32;
                    } else if told {
                        leaked.insert(format!("{stage}（好感 {favor}）{}被告知色情话题 {no} {name}：淫乱 {}，欲望 {}", if asked.is_some() { "回答她的提问时" } else { "" }, a["effect"]["lewdness"], a["sex_desire"]));
                    } else if a["stage_gate"].as_str() != Some(stage) {
                        leaked.insert(format!("{stage}（好感 {favor}）色情话题 {no} 没告知也没说明原因：{a}"));
                    }
                }
            }
        }
    }
    assert!(leaked.is_empty(), "非恋人碰得到色情类话题道具（{} 条）：\n{}", leaked.len(), leaked.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
    assert!(lover_told > 0, "恋人也用不了色情类话题道具了：改过头");
}
