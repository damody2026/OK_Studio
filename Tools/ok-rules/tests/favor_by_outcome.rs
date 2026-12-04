// What a topic answer gives, as the rules actually hold it (攻略 R2 #29): every talk branch's outcome rows, by stage ×
// category × role, the favor each row carries after loading, next to what the catalogue itself says for that row
// (present, or missing and read as 0). A missing field read as 0 looks exactly like a 0 the data means.
// Run: cargo test --release --test favor_by_outcome -- --nocapture

use ok_rules::talk;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../Content/IndependentResources/StreetSocialData")
}

/// The catalogue's own favor for each node id: Some(value) as written, None when the row has no favor field.
fn raw_favor(catalogue: &Value) -> BTreeMap<String, Option<Value>> {
    let mut out = BTreeMap::new();
    let mut walk = |list: &Value| {
        for o in list.as_array().into_iter().flatten() {
            if let Some(id) = o.get("id").and_then(Value::as_str) {
                out.insert(id.to_string(), o.get("favor").cloned());
            }
        }
    };
    walk(&catalogue["nodes"]);
    out
}

#[derive(Default)]
struct Cell {
    values: BTreeMap<i64, usize>,
    missing: usize,
    rows: usize,
}

fn table() -> Option<BTreeMap<(i32, String, String), Cell>> {
    let runtime = data_dir().join("RuntimeV5");
    if !runtime.join("catalogue.json").exists() {
        return None;
    }
    let data = talk::load(&json!({"catalogue": runtime.join("catalogue.json").to_string_lossy(), "topics": runtime.join("topics.json").to_string_lossy()})).unwrap();
    let catalogue: Value = serde_json::from_str(&std::fs::read_to_string(runtime.join("catalogue.json")).unwrap()).unwrap();
    let raw = raw_favor(&catalogue);
    let mut cells: BTreeMap<(i32, String, String), Cell> = BTreeMap::new();
    for b in &data.branches {
        if b.group != "Talk" || !matches!(b.category.as_str(), "daily" | "romance" | "intimacy") {
            continue;
        }
        for m in &b.indexer {
            let Some(n) = m.node.map(|k| &data.nodes[k]) else { continue };
            let role = if n.roles.len() == 1 { n.roles[0].clone() } else { m.role.clone() };
            if role == "generic" {
                continue;
            }
            let cell = cells.entry((b.stage, b.category.clone(), role)).or_default();
            cell.rows += 1;
            *cell.values.entry(n.effect.favor.round() as i64).or_default() += 1;
            // In the catalogue without a favor field (read as 0); a line of our own (street_lines.toml) is not in it at all.
            if matches!(raw.get(&n.id), Some(None)) {
                cell.missing += 1;
            }
        }
    }
    Some(cells)
}

fn mean(c: &Cell) -> f64 {
    let sum: i64 = c.values.iter().map(|(v, k)| v * *k as i64).sum();
    sum as f64 / c.rows.max(1) as f64
}

/// The data side of R2 #29: in every stage and category an answer she likes (success) gives more than one she has no
/// interest in, and no outcome row lost its favor field (read as 0). Lists each cell that does not.
#[test]
fn success_gives_more_than_no_interest() {
    let Some(cells) = table() else { return };
    let mut wrong = Vec::new();
    for ((stage, category, role), c) in &cells {
        if c.missing > 0 && role == "success" {
            wrong.push(format!("{stage} {category} {role}：{} 行目录里没有 favor（读成 0）", c.missing));
        }
        if role != "no_interested" {
            continue;
        }
        match cells.get(&(*stage, category.clone(), "success".to_string())) {
            Some(s) if mean(s) > mean(c) => {}
            Some(s) => wrong.push(format!("{stage} {category}：success 平均 {:+.2} 不大于 no_interested {:+.2}", mean(s), mean(c))),
            None => wrong.push(format!("{stage} {category}：有 no_interested 却没有 success")),
        }
    }
    assert!(cells.len() >= 12, "只有 {} 格，资料没读到", cells.len());
    assert!(wrong.is_empty(), "选对题与她没兴趣的题给的一样（{} 条）：\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn print_favor_by_stage_category_role() {
    let Some(cells) = table() else { return };
    println!("stage category role: rows, mean favor, favor values (count), rows with no favor field in the catalogue");
    for ((stage, category, role), c) in &cells {
        let vals: Vec<String> = c.values.iter().map(|(v, k)| format!("{v:+}×{k}")).collect();
        println!("{stage} {category:<8} {role:<14} rows {:>4}  mean {:+.2}  [{}]  missing {}", c.rows, mean(c), vals.join(" "), c.missing);
    }
}
